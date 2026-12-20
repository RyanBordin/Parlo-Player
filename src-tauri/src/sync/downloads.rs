//! Keeps downloaded items in step with the server (spec 10.2), at the end of
//! each light sync: Favorites follow the starred songs, each downloaded
//! playlist whose `changed` date moved is read again, playlists deleted on
//! the server lose their download, and after a full sync each downloaded
//! album takes its songs again. Only the books change here; the app then
//! makes the downloads folder match them.

use crate::db::downloads::{self, DownloadKind};
use crate::db::{albums, favorites};
use crate::subsonic::SubsonicClient;

use super::{SyncDb, SyncError};

pub(super) async fn refresh(client: &SubsonicClient, db: &SyncDb, full: bool) -> Result<(), SyncError> {
    db.call(move |conn| {
        let favorites: Vec<String> = favorites::starred_tracks(conn)?.into_iter().map(|song| song.id).collect();
        downloads::update_item_songs(conn, DownloadKind::Favorites, "", &favorites)?;
        for id in downloads::deleted_playlists(conn)? {
            downloads::remove_item(conn, DownloadKind::Playlist, &id)?;
        }
        if full {
            for id in downloads::item_ids(conn, DownloadKind::Album)? {
                let songs = albums::songs_of_albums(conn, std::slice::from_ref(&id))?.pop().unwrap_or_default();
                // An album the full sync no longer found keeps its files.
                if !songs.is_empty() {
                    downloads::update_item_songs(conn, DownloadKind::Album, &id, &songs)?;
                }
            }
        }
        Ok(())
    })
    .await?;

    let changed = db.call(|conn| downloads::playlists_to_refresh(conn)).await?;
    for id in changed {
        // One playlist that fails is read again on the next sync.
        let (playlist, songs) = match client.get_playlist(&id).await {
            Ok(answer) => answer,
            Err(error) => {
                log::warn!("sync: could not read a downloaded playlist: {error}");
                continue;
            }
        };
        let ids: Vec<String> = songs.into_iter().map(|song| song.id).collect();
        db.call(move |conn| {
            crate::db::tracks::save_playlist_songs(conn, &playlist.id, &ids)?;
            downloads::update_item_songs(conn, DownloadKind::Playlist, &playlist.id, &ids)?;
            downloads::set_item_changed(conn, DownloadKind::Playlist, &playlist.id, playlist.changed.as_deref())
        })
        .await?;
    }
    Ok(())
}
