//! Downloads for offline listening (spec 10): what the user asked to
//! download, and the files saved for it.
//!
//! The user downloads *items*: a song, an album, a playlist or Favorites.
//! Each item holds a list of songs, and a song's file is wanted while any
//! item holds it. So a song leaving a downloaded playlist keeps its file if
//! another downloaded item still holds it (spec 10.2). This module only
//! keeps the books: the app downloads what [`missing_songs`] lists and
//! deletes what [`unwanted_downloads`] lists.

use std::collections::HashSet;

use md5::{Digest, Md5};
use rusqlite::{Connection, OptionalExtension, params};
use serde::{Deserialize, Serialize};

use super::DbResult;
use super::albums::AlbumListItem;
use super::artist_page::ArtistPage;
use super::artists::ArtistListItem;
use super::favorites::{FavoriteItem, Favorites};
use super::home::{AlbumCard, ArtistCard};
use super::library::PlaylistSummary;
use super::search::{ResultKind, SearchResults};
use super::tracks::TrackListSong;

/// What kind of thing was downloaded.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum DownloadKind {
    Song,
    Album,
    Playlist,
    /// The starred songs; its item ID is always empty.
    Favorites,
}

impl DownloadKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Song => "song",
            Self::Album => "album",
            Self::Playlist => "playlist",
            Self::Favorites => "favorites",
        }
    }

    pub fn from_name(name: &str) -> Option<Self> {
        match name {
            "song" => Some(Self::Song),
            "album" => Some(Self::Album),
            "playlist" => Some(Self::Playlist),
            "favorites" => Some(Self::Favorites),
            _ => None,
        }
    }
}

/// A downloaded item, with how much of it is on disk.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DownloadItem {
    pub kind: DownloadKind,
    pub item_id: String,
    pub added_at: i64,
    /// The album's or playlist's name, the song's title (none for Favorites,
    /// or when the library no longer has it).
    pub name: Option<String>,
    /// The album's artist, the playlist's owner, the song's artist.
    pub subtitle: Option<String>,
    pub cover_art: Option<String>,
    /// Songs the item holds.
    pub song_count: i64,
    /// Of those, the ones already saved.
    pub downloaded_count: i64,
    /// Bytes of the files already saved.
    pub size: i64,
}

impl DownloadItem {
    pub fn is_complete(&self) -> bool {
        self.downloaded_count >= self.song_count
    }
}

/// A file saved for a song.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DownloadedFile {
    pub song_id: String,
    /// Relative to the downloads folder.
    pub file_name: String,
    pub size: i64,
}

/// Everything saved, for the counter of the Downloads page (spec 6.8).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DownloadTotals {
    pub songs: i64,
    pub size: i64,
    /// Songs wanted but not saved yet.
    pub pending: i64,
}

/// File name for a song, from its ID (spec 10.3): never from text the user
/// sees, so renaming on the server breaks nothing and any ID is safe on
/// every system. Songs of different servers live in different folders.
pub fn file_name(song_id: &str, suffix: Option<&str>) -> String {
    let digest = Md5::digest(song_id.as_bytes());
    let hash: String = digest.iter().map(|b| format!("{b:02x}")).collect();
    let suffix: String = suffix
        .unwrap_or("")
        .chars()
        .filter(char::is_ascii_alphanumeric)
        .take(8)
        .collect::<String>()
        .to_ascii_lowercase();
    if suffix.is_empty() { hash } else { format!("{hash}.{suffix}") }
}

/// Starts downloading an item, or replaces the songs of one already
/// downloaded. A song item always holds just itself.
pub fn add_item(conn: &mut Connection, kind: DownloadKind, item_id: &str, songs: &[String], now: i64) -> DbResult<()> {
    let tx = conn.transaction()?;
    tx.execute(
        "INSERT INTO download_items (kind, item_id, added_at) VALUES (?1, ?2, ?3)
         ON CONFLICT (kind, item_id) DO NOTHING",
        params![kind.as_str(), item_id, now],
    )?;
    replace_songs(&tx, kind, item_id, &item_songs(kind, item_id, songs))?;
    tx.commit()?;
    Ok(())
}

/// The item's songs as read again from the server (a playlist that changed,
/// the starred songs). Does nothing for an item that is not downloaded.
/// Returns whether the item is downloaded.
pub fn update_item_songs(conn: &mut Connection, kind: DownloadKind, item_id: &str, songs: &[String]) -> DbResult<bool> {
    let tx = conn.transaction()?;
    if !item_exists(&tx, kind, item_id)? {
        return Ok(false);
    }
    replace_songs(&tx, kind, item_id, &item_songs(kind, item_id, songs))?;
    tx.commit()?;
    Ok(true)
}

/// Adds one song to a downloaded item (e.g. added to a downloaded playlist
/// in this app), without waiting for the next sync. Does nothing for an item
/// that is not downloaded.
pub fn add_song_to_item(conn: &Connection, kind: DownloadKind, item_id: &str, song_id: &str) -> DbResult<()> {
    conn.execute(
        "INSERT OR IGNORE INTO download_item_songs (kind, item_id, song_id)
         SELECT kind, item_id, ?3 FROM download_items WHERE kind = ?1 AND item_id = ?2",
        params![kind.as_str(), item_id, song_id],
    )?;
    Ok(())
}

/// Removes one song from a downloaded item (e.g. unstarred with Favorites
/// downloaded). Its file goes only if no other item holds it.
pub fn remove_song_from_item(conn: &Connection, kind: DownloadKind, item_id: &str, song_id: &str) -> DbResult<()> {
    conn.execute(
        "DELETE FROM download_item_songs WHERE kind = ?1 AND item_id = ?2 AND song_id = ?3",
        params![kind.as_str(), item_id, song_id],
    )?;
    Ok(())
}

/// Stops downloading an item. Files that no other item holds become
/// unwanted.
pub fn remove_item(conn: &mut Connection, kind: DownloadKind, item_id: &str) -> DbResult<()> {
    let tx = conn.transaction()?;
    tx.execute("DELETE FROM download_items WHERE kind = ?1 AND item_id = ?2", params![kind.as_str(), item_id])?;
    tx.execute("DELETE FROM download_item_songs WHERE kind = ?1 AND item_id = ?2", params![kind.as_str(), item_id])?;
    tx.commit()?;
    Ok(())
}

/// Stops downloading everything ("Remove all downloads", spec 6.10): every
/// file becomes unwanted.
pub fn remove_all_items(conn: &Connection) -> DbResult<()> {
    conn.execute_batch("DELETE FROM download_items; DELETE FROM download_item_songs;")?;
    Ok(())
}

/// Whether the user downloaded this item.
pub fn is_item_downloaded(conn: &Connection, kind: DownloadKind, item_id: &str) -> DbResult<bool> {
    item_exists(conn, kind, item_id)
}

/// One downloaded item with its progress, or `None` if it is not downloaded.
pub fn item(conn: &Connection, kind: DownloadKind, item_id: &str) -> DbResult<Option<DownloadItem>> {
    Ok(query_items(conn, "WHERE i.kind = ?1 AND i.item_id = ?2", params![kind.as_str(), item_id])?.pop())
}

/// Every downloaded item, last downloaded first (spec 6.8).
pub fn items(conn: &Connection) -> DbResult<Vec<DownloadItem>> {
    query_items(conn, "", [])
}

/// The songs to download, in the order their items were added: songs some
/// item holds that have no file yet.
pub fn missing_songs(conn: &Connection) -> DbResult<Vec<String>> {
    let mut stmt = conn.prepare(
        "SELECT s.song_id FROM download_item_songs s
         JOIN download_items i ON i.kind = s.kind AND i.item_id = s.item_id
         WHERE s.song_id NOT IN (SELECT song_id FROM downloads)
         GROUP BY s.song_id
         ORDER BY MIN(i.added_at), s.song_id",
    )?;
    let ids = stmt.query_map([], |row| row.get(0))?.collect::<Result<_, _>>()?;
    Ok(ids)
}

/// Files no item holds any more: the app deletes them, then calls
/// [`forget_download`].
pub fn unwanted_downloads(conn: &Connection) -> DbResult<Vec<DownloadedFile>> {
    let mut stmt = conn.prepare(
        "SELECT song_id, file_name, size FROM downloads
         WHERE song_id NOT IN (SELECT song_id FROM download_item_songs)
         ORDER BY song_id",
    )?;
    let files = stmt.query_map([], downloaded_file_row)?.collect::<Result<_, _>>()?;
    Ok(files)
}

/// Records a file saved for a song.
pub fn record_download(conn: &Connection, song_id: &str, file_name: &str, size: i64, suffix: Option<&str>, now: i64) -> DbResult<()> {
    conn.execute(
        "INSERT INTO downloads (song_id, file_name, size, suffix, downloaded_at) VALUES (?1, ?2, ?3, ?4, ?5)
         ON CONFLICT (song_id) DO UPDATE SET
             file_name = excluded.file_name, size = excluded.size,
             suffix = excluded.suffix, downloaded_at = excluded.downloaded_at",
        params![song_id, file_name, size, suffix, now],
    )?;
    Ok(())
}

/// Forgets a song's file, once it was deleted (or found missing on disk).
pub fn forget_download(conn: &Connection, song_id: &str) -> DbResult<()> {
    conn.execute("DELETE FROM downloads WHERE song_id = ?1", [song_id])?;
    Ok(())
}

/// The file saved for a song, if any: playback uses it instead of the
/// server (spec 10.4).
pub fn downloaded_file(conn: &Connection, song_id: &str) -> DbResult<Option<DownloadedFile>> {
    let file = conn
        .query_row("SELECT song_id, file_name, size FROM downloads WHERE song_id = ?1", [song_id], downloaded_file_row)
        .optional()?;
    Ok(file)
}

/// Of these songs, the ones with a file saved (the "downloaded" badge).
pub fn downloaded_song_ids(conn: &Connection, ids: &[String]) -> DbResult<HashSet<String>> {
    let mut stmt = conn.prepare("SELECT song_id FROM downloads WHERE song_id IN (SELECT value FROM json_each(?1))")?;
    let json = serde_json::to_string(ids).unwrap_or_else(|_| "[]".into());
    let ids = stmt.query_map([json], |row| row.get(0))?.collect::<Result<_, _>>()?;
    Ok(ids)
}

/// Every song with a file saved: the "downloaded" badge of the lists.
pub fn all_downloaded_song_ids(conn: &Connection) -> DbResult<Vec<String>> {
    let mut stmt = conn.prepare("SELECT song_id FROM downloads ORDER BY song_id")?;
    let ids = stmt.query_map([], |row| row.get(0))?.collect::<Result<_, _>>()?;
    Ok(ids)
}

/// Counter of the Downloads page and of Settings → Downloads.
pub fn totals(conn: &Connection) -> DbResult<DownloadTotals> {
    let (songs, size) = conn.query_row("SELECT COUNT(*), COALESCE(SUM(size), 0) FROM downloads", [], |row| {
        Ok((row.get(0)?, row.get(1)?))
    })?;
    let pending = conn.query_row(
        "SELECT COUNT(DISTINCT song_id) FROM download_item_songs
         WHERE song_id NOT IN (SELECT song_id FROM downloads)",
        [],
        |row| row.get(0),
    )?;
    Ok(DownloadTotals { songs, size, pending })
}

/// Downloaded playlists to read again from the server (spec 10.2): those
/// whose `changed` date in the playlist list differs from the one seen when
/// their songs were last read. Playlists no longer on the server are left
/// out: see [`deleted_playlists`].
pub fn playlists_to_refresh(conn: &Connection) -> DbResult<Vec<String>> {
    let mut stmt = conn.prepare(
        "SELECT i.item_id FROM download_items i JOIN playlists p ON p.id = i.item_id
         WHERE i.kind = 'playlist' AND (i.changed IS NULL OR p.changed IS NULL OR i.changed <> p.changed)
         ORDER BY i.added_at",
    )?;
    let ids = stmt.query_map([], |row| row.get(0))?.collect::<Result<_, _>>()?;
    Ok(ids)
}

/// Downloaded playlists that are no longer in the playlist list: deleted on
/// the server, so their downloads go too.
pub fn deleted_playlists(conn: &Connection) -> DbResult<Vec<String>> {
    let mut stmt = conn.prepare(
        "SELECT item_id FROM download_items
         WHERE kind = 'playlist' AND item_id NOT IN (SELECT id FROM playlists)
         ORDER BY item_id",
    )?;
    let ids = stmt.query_map([], |row| row.get(0))?.collect::<Result<_, _>>()?;
    Ok(ids)
}

/// Records the playlist's `changed` date its songs were read at.
pub fn set_item_changed(conn: &Connection, kind: DownloadKind, item_id: &str, changed: Option<&str>) -> DbResult<()> {
    conn.execute(
        "UPDATE download_items SET changed = ?3 WHERE kind = ?1 AND item_id = ?2",
        params![kind.as_str(), item_id, changed],
    )?;
    Ok(())
}

/// IDs of the downloaded items of one kind.
pub fn item_ids(conn: &Connection, kind: DownloadKind) -> DbResult<Vec<String>> {
    let mut stmt = conn.prepare("SELECT item_id FROM download_items WHERE kind = ?1 ORDER BY added_at")?;
    let ids = stmt.query_map([kind.as_str()], |row| row.get(0))?.collect::<Result<_, _>>()?;
    Ok(ids)
}

fn item_songs(kind: DownloadKind, item_id: &str, songs: &[String]) -> Vec<String> {
    match kind {
        DownloadKind::Song => vec![item_id.to_owned()],
        _ => songs.to_vec(),
    }
}

fn item_exists(conn: &Connection, kind: DownloadKind, item_id: &str) -> DbResult<bool> {
    let found = conn
        .query_row(
            "SELECT 1 FROM download_items WHERE kind = ?1 AND item_id = ?2",
            params![kind.as_str(), item_id],
            |_| Ok(()),
        )
        .optional()?;
    Ok(found.is_some())
}

fn replace_songs(conn: &Connection, kind: DownloadKind, item_id: &str, songs: &[String]) -> DbResult<()> {
    conn.execute("DELETE FROM download_item_songs WHERE kind = ?1 AND item_id = ?2", params![kind.as_str(), item_id])?;
    let mut insert = conn.prepare(
        "INSERT OR IGNORE INTO download_item_songs (kind, item_id, song_id) VALUES (?1, ?2, ?3)",
    )?;
    for song in songs {
        insert.execute(params![kind.as_str(), item_id, song])?;
    }
    Ok(())
}

fn query_items(conn: &Connection, filter: &str, params: impl rusqlite::Params) -> DbResult<Vec<DownloadItem>> {
    let mut stmt = conn.prepare(&format!(
        "SELECT i.kind, i.item_id, i.added_at,
                COUNT(s.song_id), COUNT(d.song_id), COALESCE(SUM(d.size), 0),
                COALESCE(al.name, pl.name, so.title),
                COALESCE(al.artist, pl.owner, so.artist),
                COALESCE(al.cover_art, pl.cover_art, so.cover_art)
         FROM download_items i
         LEFT JOIN download_item_songs s ON s.kind = i.kind AND s.item_id = i.item_id
         LEFT JOIN downloads d ON d.song_id = s.song_id
         LEFT JOIN albums al ON i.kind = 'album' AND al.id = i.item_id
         LEFT JOIN playlists pl ON i.kind = 'playlist' AND pl.id = i.item_id
         LEFT JOIN songs so ON i.kind = 'song' AND so.id = i.item_id
         {filter}
         GROUP BY i.kind, i.item_id
         ORDER BY i.added_at DESC, i.kind, i.item_id"
    ))?;
    let rows = stmt.query_map(params, |row| {
        let kind: String = row.get(0)?;
        let item = DownloadItem {
            kind: DownloadKind::Song,
            item_id: row.get(1)?,
            added_at: row.get(2)?,
            name: row.get(6)?,
            subtitle: row.get(7)?,
            cover_art: row.get(8)?,
            song_count: row.get(3)?,
            downloaded_count: row.get(4)?,
            size: row.get(5)?,
        };
        Ok((kind, item))
    })?;
    let mut items = Vec::new();
    for row in rows {
        let (kind, item) = row?;
        // A kind written by a newer version of the app is skipped.
        let Some(kind) = DownloadKind::from_name(&kind) else { continue };
        items.push(DownloadItem { kind, ..item });
    }
    Ok(items)
}

fn downloaded_file_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<DownloadedFile> {
    Ok(DownloadedFile { song_id: row.get(0)?, file_name: row.get(1)?, size: row.get(2)? })
}

/// The covers kept with the downloads, outside the cover cache's limit, so
/// they show offline (spec 10.3): of the songs saved, of their albums and of
/// the playlists downloaded.
pub fn wanted_cover_ids(conn: &Connection) -> DbResult<HashSet<String>> {
    let mut stmt = conn.prepare(
        "SELECT s.cover_art FROM songs s JOIN downloads d ON d.song_id = s.id WHERE s.cover_art IS NOT NULL
         UNION
         SELECT al.cover_art FROM albums al
          WHERE al.cover_art IS NOT NULL
            AND al.id IN (SELECT s.album_id FROM songs s JOIN downloads d ON d.song_id = s.id)
         UNION
         SELECT p.cover_art FROM playlists p JOIN download_items i ON i.kind = 'playlist' AND i.item_id = p.id
          WHERE p.cover_art IS NOT NULL",
    )?;
    let ids = stmt.query_map([], |row| row.get(0))?.collect::<Result<_, _>>()?;
    Ok(ids)
}

/// File name of a kept cover: a hash of its ID, never server text.
pub fn cover_file_name(cover_id: &str) -> String {
    let digest = Md5::digest(format!("cover\n{cover_id}").as_bytes());
    let hex: String = digest.iter().map(|b| format!("{b:02x}")).collect();
    format!("{hex}.img")
}

/// What offline mode shows (spec 10.4): the songs with a file saved, the
/// albums with at least one of them, their artists (album artists and
/// featured ones) and the playlists the user downloaded.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct OfflineScope {
    pub songs: HashSet<String>,
    pub albums: HashSet<String>,
    pub artists: HashSet<String>,
    pub playlists: HashSet<String>,
}

pub fn offline_scope(conn: &Connection) -> DbResult<OfflineScope> {
    let set = |sql: &str| -> DbResult<HashSet<String>> {
        let mut stmt = conn.prepare(sql)?;
        let ids = stmt.query_map([], |row| row.get(0))?.collect::<Result<_, _>>()?;
        Ok(ids)
    };
    Ok(OfflineScope {
        songs: set("SELECT song_id FROM downloads")?,
        albums: set(
            "SELECT DISTINCT s.album_id FROM songs s JOIN downloads d ON d.song_id = s.id
              WHERE s.album_id IS NOT NULL",
        )?,
        artists: set(
            "SELECT sa.artist_id FROM song_artists sa JOIN downloads d ON d.song_id = sa.song_id
             UNION
             SELECT al.artist_id FROM albums al
              WHERE al.artist_id IS NOT NULL
                AND al.id IN (SELECT s.album_id FROM songs s JOIN downloads d ON d.song_id = s.id)",
        )?,
        playlists: set("SELECT item_id FROM download_items WHERE kind = 'playlist'")?,
    })
}

/// Offline, each list keeps only what can play (spec 10.4). One method per
/// screen, called by the app's commands while the server cannot be reached.
impl OfflineScope {
    pub fn keep_songs(&self, songs: &mut Vec<TrackListSong>) {
        songs.retain(|song| self.songs.contains(&song.id));
    }

    pub fn keep_song_ids(&self, ids: &mut Vec<String>) {
        ids.retain(|id| self.songs.contains(id));
    }

    pub fn keep_albums(&self, albums: &mut Vec<AlbumListItem>) {
        albums.retain(|album| self.albums.contains(&album.id));
    }

    pub fn keep_album_cards(&self, albums: &mut Vec<AlbumCard>) {
        albums.retain(|album| self.albums.contains(&album.id));
    }

    pub fn keep_artists(&self, artists: &mut Vec<ArtistListItem>) {
        artists.retain(|artist| self.artists.contains(&artist.id));
    }

    pub fn keep_artist_cards(&self, artists: &mut Vec<ArtistCard>) {
        artists.retain(|artist| self.artists.contains(&artist.id));
    }

    /// Only the playlists the user downloaded.
    pub fn keep_playlists(&self, playlists: &mut Vec<PlaylistSummary>) {
        playlists.retain(|playlist| self.playlists.contains(&playlist.id));
    }

    pub fn keep_favorites(&self, favorites: &mut Favorites) {
        self.keep_album_cards(&mut favorites.albums);
        self.keep_artist_cards(&mut favorites.artists);
        self.keep_songs(&mut favorites.songs);
        favorites.recent.retain(|item| match item {
            FavoriteItem::Album(album) => self.albums.contains(&album.id),
            FavoriteItem::Artist(artist) => self.artists.contains(&artist.id),
            FavoriteItem::Song(song) => self.songs.contains(&song.id),
        });
    }

    pub fn keep_artist_page(&self, page: &mut ArtistPage) {
        self.keep_songs(&mut page.songs);
        self.keep_album_cards(&mut page.albums);
        self.keep_album_cards(&mut page.singles_and_eps);
        self.keep_album_cards(&mut page.appears_on);
    }

    /// The best result moves to the first list that still has items.
    pub fn keep_search(&self, results: &mut SearchResults) {
        self.keep_song_ids(&mut results.song_ids);
        self.keep_songs(&mut results.top_songs);
        results.albums.retain(|album| self.albums.contains(&album.id));
        results.artists.retain(|artist| self.artists.contains(&artist.id));
        let has = |kind: ResultKind| match kind {
            ResultKind::Song => !results.song_ids.is_empty(),
            ResultKind::Album => !results.albums.is_empty(),
            ResultKind::Artist => !results.artists.is_empty(),
        };
        results.best = results
            .best
            .filter(|&kind| has(kind))
            .or_else(|| [ResultKind::Song, ResultKind::Album, ResultKind::Artist].into_iter().find(|&kind| has(kind)));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::open_in_memory;

    fn ids(list: &[&str]) -> Vec<String> {
        list.iter().map(|s| s.to_string()).collect()
    }

    fn sorted(mut list: Vec<String>) -> Vec<String> {
        list.sort();
        list
    }

    fn save_all_missing(conn: &Connection) {
        for id in missing_songs(conn).unwrap() {
            record_download(conn, &id, &file_name(&id, Some("flac")), 100, Some("flac"), 1).unwrap();
        }
    }

    #[test]
    fn offline_scope_holds_what_is_downloaded_and_its_albums_and_artists() {
        let mut conn = open_in_memory().unwrap();
        conn.execute_batch(
            "INSERT INTO albums (id, name, artist_id, raw_json) VALUES ('al1', 'A', 'band', '{}'), ('al2', 'B', 'other', '{}');
             INSERT INTO songs (id, title, album_id, raw_json) VALUES ('s1', 'One', 'al1', '{}'), ('s2', 'Two', 'al2', '{}');
             INSERT INTO song_artists (song_id, artist_id, role) VALUES ('s1', 'singer', 'artist'), ('s2', 'nobody', 'artist');",
        )
        .unwrap();
        add_item(&mut conn, DownloadKind::Playlist, "p1", &ids(&["s1", "s2"]), 1).unwrap();
        record_download(&conn, "s1", "x.flac", 100, Some("flac"), 2).unwrap();

        let scope = offline_scope(&conn).unwrap();
        let set = |list: &[&str]| list.iter().map(|s| s.to_string()).collect::<HashSet<_>>();
        assert_eq!(scope.songs, set(&["s1"]));
        assert_eq!(scope.albums, set(&["al1"]));
        assert_eq!(scope.artists, set(&["singer", "band"]));
        assert_eq!(scope.playlists, set(&["p1"]));
    }

    #[test]
    fn offline_search_moves_the_best_result_to_a_list_that_kept_items() {
        let scope = OfflineScope { songs: ["s2".to_string()].into(), ..OfflineScope::default() };
        let search = |best| SearchResults { song_ids: ids(&["s1", "s2"]), best: Some(best), ..SearchResults::default() };

        // The best album is gone: the songs that stay take its place.
        let mut results = search(ResultKind::Album);
        scope.keep_search(&mut results);
        assert_eq!(results.song_ids, ids(&["s2"]));
        assert_eq!(results.best, Some(ResultKind::Song));

        // Nothing downloaded matches: no best result.
        let mut results = search(ResultKind::Song);
        OfflineScope::default().keep_search(&mut results);
        assert!(results.song_ids.is_empty());
        assert_eq!(results.best, None);
    }

    #[test]
    fn covers_of_songs_albums_and_playlists_downloaded_are_kept() {
        let mut conn = open_in_memory().unwrap();
        conn.execute_batch(
            "INSERT INTO albums (id, name, cover_art, raw_json) VALUES ('al1', 'A', 'c-al1', '{}'), ('al2', 'B', 'c-al2', '{}');
             INSERT INTO songs (id, title, album_id, cover_art, raw_json) VALUES ('s1', 'One', 'al1', 'c-s1', '{}'), ('s2', 'Two', 'al2', 'c-s2', '{}');
             INSERT INTO playlists (id, name, cover_art, raw_json) VALUES ('p1', 'Mix', 'c-p1', '{}');",
        )
        .unwrap();
        add_item(&mut conn, DownloadKind::Playlist, "p1", &ids(&["s1", "s2"]), 1).unwrap();
        record_download(&conn, "s1", "x.flac", 100, Some("flac"), 2).unwrap();

        let wanted = sorted(wanted_cover_ids(&conn).unwrap().into_iter().collect());
        assert_eq!(wanted, ids(&["c-al1", "c-p1", "c-s1"]));
        assert_ne!(cover_file_name("a"), cover_file_name("b"));
        assert!(cover_file_name("../x").ends_with(".img") && !cover_file_name("../x").contains('/'));
    }

    #[test]
    fn file_names_come_from_the_id_and_are_safe() {
        let name = file_name("../a b/ç", Some("FLAC"));
        assert!(name.ends_with(".flac"), "{name}");
        assert!(name.chars().all(|c| c.is_ascii_alphanumeric() || c == '.'), "{name}");
        assert_eq!(name, file_name("../a b/ç", Some("flac")));
        assert_ne!(file_name("1", Some("mp3")), file_name("2", Some("mp3")));
        assert!(!file_name("1", None).contains('.'));
        assert!(!file_name("1", Some("../x")).contains('/'));
    }

    #[test]
    fn a_new_item_lists_its_songs_as_missing() {
        let mut conn = open_in_memory().unwrap();
        add_item(&mut conn, DownloadKind::Album, "al1", &ids(&["s1", "s2"]), 10).unwrap();
        assert_eq!(missing_songs(&conn).unwrap(), ids(&["s1", "s2"]));

        record_download(&conn, "s1", "x.flac", 300, Some("flac"), 11).unwrap();
        assert_eq!(missing_songs(&conn).unwrap(), ids(&["s2"]));

        let item = item(&conn, DownloadKind::Album, "al1").unwrap().unwrap();
        assert_eq!((item.song_count, item.downloaded_count, item.size), (2, 1, 300));
        assert!(!item.is_complete());
    }

    #[test]
    fn a_song_item_holds_only_itself() {
        let mut conn = open_in_memory().unwrap();
        add_item(&mut conn, DownloadKind::Song, "s9", &ids(&["other"]), 1).unwrap();
        assert_eq!(missing_songs(&conn).unwrap(), ids(&["s9"]));
    }

    #[test]
    fn songs_are_downloaded_in_the_order_items_were_added() {
        let mut conn = open_in_memory().unwrap();
        add_item(&mut conn, DownloadKind::Playlist, "p2", &ids(&["b"]), 20).unwrap();
        add_item(&mut conn, DownloadKind::Playlist, "p1", &ids(&["c", "a"]), 10).unwrap();
        assert_eq!(missing_songs(&conn).unwrap(), ids(&["a", "c", "b"]));
    }

    #[test]
    fn a_song_leaving_a_playlist_is_unwanted_unless_another_item_holds_it() {
        let mut conn = open_in_memory().unwrap();
        add_item(&mut conn, DownloadKind::Playlist, "p1", &ids(&["s1", "s2", "s3"]), 1).unwrap();
        add_item(&mut conn, DownloadKind::Playlist, "p2", &ids(&["s2"]), 2).unwrap();
        add_item(&mut conn, DownloadKind::Song, "s3", &[], 3).unwrap();
        save_all_missing(&conn);

        // The playlist changed on the server: every song left it.
        assert!(update_item_songs(&mut conn, DownloadKind::Playlist, "p1", &ids(&["s4"])).unwrap());

        let unwanted: Vec<String> = unwanted_downloads(&conn).unwrap().into_iter().map(|f| f.song_id).collect();
        assert_eq!(unwanted, ids(&["s1"]), "s2 is in p2 and s3 was downloaded by itself");
        assert_eq!(missing_songs(&conn).unwrap(), ids(&["s4"]));
    }

    #[test]
    fn removing_an_item_frees_only_the_songs_no_other_item_holds() {
        let mut conn = open_in_memory().unwrap();
        add_item(&mut conn, DownloadKind::Album, "al1", &ids(&["s1", "s2"]), 1).unwrap();
        add_item(&mut conn, DownloadKind::Favorites, "", &ids(&["s2"]), 2).unwrap();
        save_all_missing(&conn);

        remove_item(&mut conn, DownloadKind::Album, "al1").unwrap();
        let unwanted: Vec<String> = unwanted_downloads(&conn).unwrap().into_iter().map(|f| f.song_id).collect();
        assert_eq!(unwanted, ids(&["s1"]));
        assert!(!is_item_downloaded(&conn, DownloadKind::Album, "al1").unwrap());

        forget_download(&conn, "s1").unwrap();
        assert!(unwanted_downloads(&conn).unwrap().is_empty());
        assert!(downloaded_file(&conn, "s1").unwrap().is_none());
        assert!(downloaded_file(&conn, "s2").unwrap().is_some());
    }

    #[test]
    fn updating_an_item_that_is_not_downloaded_does_nothing() {
        let mut conn = open_in_memory().unwrap();
        assert!(!update_item_songs(&mut conn, DownloadKind::Playlist, "p1", &ids(&["s1"])).unwrap());
        add_song_to_item(&conn, DownloadKind::Playlist, "p1", "s1").unwrap();
        assert!(missing_songs(&conn).unwrap().is_empty());
        assert!(items(&conn).unwrap().is_empty());
    }

    #[test]
    fn songs_can_join_and_leave_a_downloaded_item_one_at_a_time() {
        let mut conn = open_in_memory().unwrap();
        add_item(&mut conn, DownloadKind::Favorites, "", &ids(&["s1"]), 1).unwrap();
        add_song_to_item(&conn, DownloadKind::Favorites, "", "s2").unwrap();
        add_song_to_item(&conn, DownloadKind::Favorites, "", "s2").unwrap();
        assert_eq!(sorted(missing_songs(&conn).unwrap()), ids(&["s1", "s2"]));

        save_all_missing(&conn);
        remove_song_from_item(&conn, DownloadKind::Favorites, "", "s1").unwrap();
        let unwanted: Vec<String> = unwanted_downloads(&conn).unwrap().into_iter().map(|f| f.song_id).collect();
        assert_eq!(unwanted, ids(&["s1"]));
    }

    #[test]
    fn items_are_listed_last_downloaded_first_with_their_progress() {
        let mut conn = open_in_memory().unwrap();
        add_item(&mut conn, DownloadKind::Album, "al1", &ids(&["s1", "s2"]), 1).unwrap();
        add_item(&mut conn, DownloadKind::Playlist, "p1", &ids(&["s2", "s3"]), 2).unwrap();
        record_download(&conn, "s2", "f", 50, None, 3).unwrap();

        let listed = items(&conn).unwrap();
        assert_eq!(listed.iter().map(|i| i.item_id.as_str()).collect::<Vec<_>>(), ["p1", "al1"]);
        assert_eq!((listed[0].song_count, listed[0].downloaded_count, listed[0].size), (2, 1, 50));
        assert_eq!(listed[0].kind, DownloadKind::Playlist);
    }

    #[test]
    fn items_carry_the_name_and_cover_of_the_library() {
        let mut conn = open_in_memory().unwrap();
        conn.execute(
            "INSERT INTO albums (id, name, artist, cover_art, raw_json) VALUES ('al1', 'Live', 'Band', 'c1', '{}')",
            [],
        )
        .unwrap();
        add_item(&mut conn, DownloadKind::Album, "al1", &ids(&["s1"]), 1).unwrap();
        add_item(&mut conn, DownloadKind::Favorites, "", &[], 2).unwrap();
        let album = item(&conn, DownloadKind::Album, "al1").unwrap().unwrap();
        assert_eq!(
            (album.name.as_deref(), album.subtitle.as_deref(), album.cover_art.as_deref()),
            (Some("Live"), Some("Band"), Some("c1"))
        );
        assert_eq!(item(&conn, DownloadKind::Favorites, "").unwrap().unwrap().name, None);
    }

    fn playlist(conn: &Connection, id: &str, changed: &str) {
        conn.execute(
            "INSERT OR REPLACE INTO playlists (id, name, changed, raw_json) VALUES (?1, ?1, ?2, '{}')",
            params![id, changed],
        )
        .unwrap();
    }

    #[test]
    fn only_playlists_changed_since_their_last_read_are_refreshed() {
        let mut conn = open_in_memory().unwrap();
        playlist(&conn, "p1", "2026-12-01");
        playlist(&conn, "p2", "2026-12-01");
        add_item(&mut conn, DownloadKind::Playlist, "p1", &[], 1).unwrap();
        add_item(&mut conn, DownloadKind::Playlist, "p2", &[], 2).unwrap();
        assert_eq!(playlists_to_refresh(&conn).unwrap(), ids(&["p1", "p2"]), "never read with a date");

        set_item_changed(&conn, DownloadKind::Playlist, "p1", Some("2026-12-01")).unwrap();
        set_item_changed(&conn, DownloadKind::Playlist, "p2", Some("2026-12-01")).unwrap();
        assert!(playlists_to_refresh(&conn).unwrap().is_empty());

        playlist(&conn, "p2", "2026-12-20");
        assert_eq!(playlists_to_refresh(&conn).unwrap(), ids(&["p2"]));
    }

    #[test]
    fn playlists_gone_from_the_server_are_listed_as_deleted() {
        let mut conn = open_in_memory().unwrap();
        playlist(&conn, "p1", "x");
        add_item(&mut conn, DownloadKind::Playlist, "p1", &[], 1).unwrap();
        add_item(&mut conn, DownloadKind::Playlist, "gone", &[], 2).unwrap();
        add_item(&mut conn, DownloadKind::Album, "al1", &[], 3).unwrap();
        assert_eq!(deleted_playlists(&conn).unwrap(), ids(&["gone"]));
        assert!(!playlists_to_refresh(&conn).unwrap().contains(&"gone".to_string()));
        assert_eq!(item_ids(&conn, DownloadKind::Album).unwrap(), ids(&["al1"]));
    }

    #[test]
    fn downloading_an_item_again_keeps_its_date() {
        let mut conn = open_in_memory().unwrap();
        add_item(&mut conn, DownloadKind::Album, "al1", &ids(&["s1"]), 1).unwrap();
        add_item(&mut conn, DownloadKind::Album, "al1", &ids(&["s1", "s2"]), 9).unwrap();
        let item = item(&conn, DownloadKind::Album, "al1").unwrap().unwrap();
        assert_eq!((item.added_at, item.song_count), (1, 2));
    }

    #[test]
    fn totals_count_files_size_and_pending_songs() {
        let mut conn = open_in_memory().unwrap();
        add_item(&mut conn, DownloadKind::Playlist, "p1", &ids(&["s1", "s2", "s3"]), 1).unwrap();
        record_download(&conn, "s1", "a", 1000, None, 2).unwrap();
        record_download(&conn, "s2", "b", 500, None, 2).unwrap();
        assert_eq!(totals(&conn).unwrap(), DownloadTotals { songs: 2, size: 1500, pending: 1 });
        assert_eq!(downloaded_song_ids(&conn, &ids(&["s1", "s3", "x"])).unwrap(), HashSet::from(["s1".to_string()]));
        assert_eq!(all_downloaded_song_ids(&conn).unwrap(), ids(&["s1", "s2"]));
    }

    #[test]
    fn removing_everything_makes_every_file_unwanted() {
        let mut conn = open_in_memory().unwrap();
        add_item(&mut conn, DownloadKind::Album, "al1", &ids(&["s1"]), 1).unwrap();
        add_item(&mut conn, DownloadKind::Song, "s2", &[], 1).unwrap();
        save_all_missing(&conn);
        remove_all_items(&conn).unwrap();
        assert_eq!(unwanted_downloads(&conn).unwrap().len(), 2);
        assert!(items(&conn).unwrap().is_empty());
    }

    #[test]
    fn a_library_rebuild_does_not_touch_downloads() {
        let mut conn = open_in_memory().unwrap();
        add_item(&mut conn, DownloadKind::Playlist, "p1", &ids(&["s1"]), 1).unwrap();
        save_all_missing(&conn);
        crate::db::library::begin_full_sync(&conn).unwrap();
        crate::db::library::finish_rebuild(&mut conn, None, 5).unwrap();
        assert!(unwanted_downloads(&conn).unwrap().is_empty());
        assert_eq!(items(&conn).unwrap().len(), 1);
    }
}
