//! Offline downloads (spec 10): copies kept inside the app, played instead
//! of the server's stream.
//!
//! `parlo_core::db::downloads` keeps the books (what the user downloaded and
//! which files exist); this module makes the folder match them. Each
//! [`OfflineDownloads::reconcile`] deletes the files no download needs any
//! more and starts up to two workers, which download the missing songs one
//! by one until none is left. Every file is written as `.part` first and
//! renamed at the end, so a file in the folder is always whole. The UI hears
//! `downloads-changed` after each change.
//!
//! The workers wait (spec 6.10, 10.3) while the user paused them, while the
//! phone is on mobile data with "Wi-Fi only" on, and while the disk has less
//! than 1 GB free.

use std::collections::HashSet;
use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard};

use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager};

use crate::db::{self, downloads, items};
use crate::downloads::naming;
use crate::settings::{AppSettings, StreamMode};
use crate::state::{ActiveLibrary, AppState};
use crate::subsonic::SubsonicError;

pub const DOWNLOADS_CHANGED_EVENT: &str = "downloads-changed";
/// Files downloaded at the same time, so playback keeps its bandwidth.
const WORKERS: usize = 2;
/// Below this much free space the downloads pause (spec 10.3).
const MIN_FREE_BYTES: u64 = 1024 * 1024 * 1024;

/// Size of the covers kept with the downloads: large enough for Now Playing.
const COVER_SIZE: u32 = 512;

/// Folder of the covers inside an account's downloads folder (spec 10.3).
const COVERS_FOLDER: &str = "covers";

#[derive(Default)]
struct Work {
    /// Database of the library the workers serve. Signing in to another one
    /// (or moving the folder) makes the old workers stop.
    library: Option<PathBuf>,
    workers: usize,
    /// Songs a worker is downloading.
    running: HashSet<String>,
    /// Songs that failed since the last reconcile: tried again on the next.
    failed: HashSet<String>,
    /// "Pause" of the Downloads page; this session only.
    paused: bool,
    /// The phone is on mobile data (told by the interface).
    metered: bool,
    /// The last check found less than `MIN_FREE_BYTES` free.
    low_space: bool,
    /// The covers are being brought in line with the downloads.
    keeping_covers: bool,
}

/// Why the downloads wait, for the Downloads page and the settings.
#[derive(Debug, Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DownloadStatus {
    pub paused: bool,
    /// Waiting for Wi-Fi (Android, "Wi-Fi only").
    pub waiting_for_wifi: bool,
    pub low_space: bool,
    /// Free bytes on the disk of the downloads folder, if known.
    pub free_bytes: Option<u64>,
    /// The folder of this account's downloads.
    pub folder: String,
}

pub struct OfflineDownloads {
    app: AppHandle,
    work: Mutex<Work>,
}

impl OfflineDownloads {
    pub fn new(app: AppHandle) -> Arc<Self> {
        Arc::new(Self { app, work: Mutex::new(Work::default()) })
    }

    fn lock(&self) -> MutexGuard<'_, Work> {
        self.work.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    fn settings(&self) -> AppSettings {
        self.app.state::<Arc<AppState>>().settings()
    }

    /// Makes the folder match the books: deletes what no download needs and
    /// downloads what is missing. Call after any change to the downloads and
    /// once the library is active.
    pub fn reconcile(self: &Arc<Self>) {
        let this = Arc::clone(self);
        tauri::async_runtime::spawn(async move { this.reconcile_now().await });
    }

    async fn reconcile_now(self: Arc<Self>) {
        let Some(library) = self.app.state::<Arc<AppState>>().active() else { return };
        let dir = folder(&library, &self.settings());
        self.delete_unwanted(&library, &dir).await;
        let wanted = {
            let mut work = self.lock();
            if work.library.as_ref() != Some(&library.db_path) {
                let (paused, metered) = (work.paused, work.metered);
                *work = Work { library: Some(library.db_path.clone()), paused, metered, ..Work::default() };
            }
            work.failed.clear();
            work.low_space = is_low_on_space(&dir);
            if self.waits(&work) {
                0
            } else {
                let wanted = WORKERS.saturating_sub(work.workers);
                work.workers += wanted;
                wanted
            }
        };
        for _ in 0..wanted {
            let this = Arc::clone(&self);
            let library = library.clone();
            tauri::async_runtime::spawn(async move { this.work(library).await });
        }
        self.emit_changed();
    }

    /// Whether the workers must wait instead of downloading.
    fn waits(&self, work: &Work) -> bool {
        work.paused || work.low_space || (work.metered && self.settings().download_wifi_only)
    }

    async fn work(self: Arc<Self>, library: ActiveLibrary) {
        loop {
            let settings = self.settings();
            let dir = folder(&library, &settings);
            let missing = blocking(&library, |conn| downloads::missing_songs(conn)).await.unwrap_or_default();
            // `Err(last)`: nothing left for this worker (or it must wait);
            // `last` if it was the last one running.
            let next = {
                let mut work = self.lock();
                let mine = work.library.as_ref() == Some(&library.db_path);
                if mine && !missing.is_empty() {
                    work.low_space = is_low_on_space(&dir);
                }
                let next = if mine && !self.waits(&work) {
                    missing.into_iter().find(|id| !work.running.contains(id) && !work.failed.contains(id))
                } else {
                    None
                };
                match next {
                    Some(id) => {
                        work.running.insert(id.clone());
                        Ok(id)
                    }
                    None => {
                        if mine {
                            work.workers -= 1;
                        }
                        Err(mine && work.workers == 0)
                    }
                }
            };
            let next = match next {
                Ok(id) => id,
                Err(last) => {
                    if last {
                        // A song may have left its downloads while it was downloading.
                        self.delete_unwanted(&library, &dir).await;
                        self.keep_covers(&library, &dir).await;
                    }
                    self.emit_changed();
                    return;
                }
            };

            let result = self.download(&library, &dir, &settings, &next).await;
            {
                let mut work = self.lock();
                work.running.remove(&next);
                if let Err(error) = &result {
                    log::warn!("offline: could not download a song: {error}");
                    work.failed.insert(next);
                }
            }
            self.emit_changed();
        }
    }

    /// Downloads one song in the quality of the settings (the original file
    /// by default, never converted) and records it.
    async fn download(&self, library: &ActiveLibrary, dir: &Path, settings: &AppSettings, song_id: &str) -> Result<(), String> {
        let id = song_id.to_owned();
        let song = blocking(library, move |conn| items::save_songs(conn, &[id]))
            .await
            .map_err(|e| e.to_string())?
            .pop();
        let quality = settings.download;
        let extension = match quality.mode {
            StreamMode::Original => song.as_ref().map(naming::extension).unwrap_or_else(|| "bin".into()),
            StreamMode::Converted => quality.format.as_str().to_owned(),
        };
        let file_name = downloads::file_name(song_id, Some(&extension));
        fs::create_dir_all(dir).map_err(|e| e.to_string())?;
        let path = dir.join(&file_name);

        let response = match quality.mode {
            StreamMode::Original => library.client.download(song_id).await,
            StreamMode::Converted => library.client.download_converted(song_id, &quality).await,
        };
        let mut response = response.map_err(|e| e.to_string())?;
        let part = part_path(&path);
        let written = async {
            let mut file = fs::File::create(&part)?;
            while let Some(chunk) = response.chunk().await.map_err(|e| io::Error::other(SubsonicError::from(e)))? {
                file.write_all(&chunk)?;
            }
            file.flush()?;
            drop(file);
            fs::rename(&part, &path)
        }
        .await;
        if let Err(error) = written {
            let _ = fs::remove_file(&part);
            return Err(error.to_string());
        }

        let size = fs::metadata(&path).map(|m| m.len() as i64).unwrap_or(0);
        let id = song_id.to_owned();
        let now = crate::sync::now();
        blocking(library, move |conn| downloads::record_download(conn, &id, &file_name, size, Some(&extension), now))
            .await
            .map_err(|e| e.to_string())
    }

    /// Deletes the files no download needs any more.
    async fn delete_unwanted(&self, library: &ActiveLibrary, dir: &Path) {
        let dir = dir.to_path_buf();
        let result = blocking(library, move |conn| {
            for file in downloads::unwanted_downloads(conn)? {
                match fs::remove_file(dir.join(&file.file_name)) {
                    Ok(()) => {}
                    Err(error) if error.kind() == io::ErrorKind::NotFound => {}
                    Err(error) => {
                        log::warn!("offline: could not delete a download: {error}");
                        continue;
                    }
                }
                downloads::forget_download(conn, &file.song_id)?;
            }
            Ok(())
        })
        .await;
        if let Err(error) = result {
            log::warn!("offline: could not clean the downloads: {error}");
        }
    }

    /// Saves the covers of what is downloaded and deletes the ones no
    /// download needs any more (spec 10.3). One run at a time; a cover that
    /// fails is tried again on the next run.
    async fn keep_covers(&self, library: &ActiveLibrary, dir: &Path) {
        {
            let mut work = self.lock();
            if work.keeping_covers {
                return;
            }
            work.keeping_covers = true;
        }
        let covers = dir.join(COVERS_FOLDER);
        let wanted = blocking(library, |conn| downloads::wanted_cover_ids(conn)).await;
        match wanted {
            Ok(wanted) => {
                let names: HashSet<String> = wanted.iter().map(|id| downloads::cover_file_name(id)).collect();
                // Covers no download needs.
                if let Ok(entries) = fs::read_dir(&covers) {
                    for entry in entries.flatten() {
                        let name = entry.file_name().to_string_lossy().into_owned();
                        if !names.contains(&name) {
                            let _ = fs::remove_file(entry.path());
                        }
                    }
                }
                for id in wanted {
                    let path = covers.join(downloads::cover_file_name(&id));
                    if path.is_file() {
                        continue;
                    }
                    if let Err(error) = save_cover(library, &path, &id).await {
                        log::warn!("offline: could not keep a cover: {error}");
                    }
                }
            }
            Err(error) => log::warn!("offline: could not list the covers to keep: {error}"),
        }
        self.lock().keeping_covers = false;
    }

    /// "Pause" / "Resume" of the Downloads page.
    pub fn set_paused(self: &Arc<Self>, paused: bool) {
        self.lock().paused = paused;
        self.reconcile();
    }

    /// The interface tells whether the phone is on mobile data (spec 6.10).
    pub fn set_metered(self: &Arc<Self>, metered: bool) {
        let changed = {
            let mut work = self.lock();
            std::mem::replace(&mut work.metered, metered) != metered
        };
        if changed {
            self.reconcile();
        }
    }

    pub fn status(&self) -> DownloadStatus {
        let settings = self.settings();
        let dir = self.app.state::<Arc<AppState>>().active().map(|library| folder(&library, &settings));
        let work = self.lock();
        DownloadStatus {
            paused: work.paused,
            waiting_for_wifi: work.metered && settings.download_wifi_only,
            low_space: work.low_space,
            free_bytes: dir.as_deref().and_then(free_space),
            folder: dir.map(|d| d.to_string_lossy().into_owned()).unwrap_or_default(),
        }
    }

    /// Moves every account's downloads from one base folder to another
    /// (Settings → Downloads → folder, desktop). The workers stop first and
    /// start again once the files are in the new place.
    pub async fn move_base(self: &Arc<Self>, from: PathBuf, to: PathBuf) -> io::Result<()> {
        self.lock().library = None;
        let result = tauri::async_runtime::spawn_blocking(move || move_children(&from, &to))
            .await
            .map_err(|e| io::Error::other(e.to_string()))?;
        self.reconcile();
        result
    }

    fn emit_changed(&self) {
        if let Err(error) = self.app.emit(DOWNLOADS_CHANGED_EVENT, ()) {
            log::warn!("offline: could not send the change: {error}");
        }
    }
}

/// The folder of the active account's downloads, in the base of the settings.
pub fn folder(library: &ActiveLibrary, settings: &AppSettings) -> PathBuf {
    library.downloads_dir(settings.downloads_folder.as_deref())
}

/// The local file of a song, if it was downloaded and is still on disk
/// (spec 10.4). A file gone from the folder is forgotten, so it is
/// downloaded again.
pub fn local_file(dir: &Path, conn: &rusqlite::Connection, song_id: &str) -> Option<PathBuf> {
    let file = downloads::downloaded_file(conn, song_id).ok()??;
    let path = dir.join(&file.file_name);
    if path.is_file() {
        return Some(path);
    }
    let _ = downloads::forget_download(conn, song_id);
    None
}

/// The kept cover of `cover_id`, if it was saved with the downloads: the
/// cover protocol serves it when the cache does not have it (spec 10.3).
pub fn downloaded_cover(library: &ActiveLibrary, settings: &AppSettings, cover_id: &str) -> Option<Vec<u8>> {
    fs::read(folder(library, settings).join(COVERS_FOLDER).join(downloads::cover_file_name(cover_id))).ok()
}

async fn save_cover(library: &ActiveLibrary, path: &Path, cover_id: &str) -> Result<(), String> {
    let bytes = library.client.get_cover_art(cover_id, COVER_SIZE).await.map_err(|e| e.to_string())?;
    if crate::covers::image_type(&bytes).is_none() {
        return Err("the server did not send an image".into());
    }
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    let part = part_path(path);
    fs::write(&part, &bytes).and_then(|()| fs::rename(&part, path)).map_err(|e| {
        let _ = fs::remove_file(&part);
        e.to_string()
    })
}

/// Free bytes on the disk of `dir` (or of its nearest existing parent).
fn free_space(dir: &Path) -> Option<u64> {
    let existing = dir.ancestors().find(|path| path.exists())?;
    fs4::available_space(existing).ok()
}

fn is_low_on_space(dir: &Path) -> bool {
    free_space(dir).is_some_and(|free| free < MIN_FREE_BYTES)
}

/// Moves each entry of `from` into `to`: a rename when both are on the same
/// disk, else a copy and a delete.
fn move_children(from: &Path, to: &Path) -> io::Result<()> {
    if from == to || !from.exists() {
        return Ok(());
    }
    fs::create_dir_all(to)?;
    for entry in fs::read_dir(from)? {
        let entry = entry?;
        let target = to.join(entry.file_name());
        if fs::rename(entry.path(), &target).is_err() {
            copy_tree(&entry.path(), &target)?;
            remove_tree(&entry.path())?;
        }
    }
    Ok(())
}

fn copy_tree(from: &Path, to: &Path) -> io::Result<()> {
    if from.is_dir() {
        fs::create_dir_all(to)?;
        for entry in fs::read_dir(from)? {
            let entry = entry?;
            copy_tree(&entry.path(), &to.join(entry.file_name()))?;
        }
        Ok(())
    } else {
        fs::copy(from, to).map(|_| ())
    }
}

fn remove_tree(path: &Path) -> io::Result<()> {
    if path.is_dir() { fs::remove_dir_all(path) } else { fs::remove_file(path) }
}

/// A database call outside the async runtime.
async fn blocking<T, F>(library: &ActiveLibrary, task: F) -> Result<T, db::DbError>
where
    F: FnOnce(&mut rusqlite::Connection) -> db::DbResult<T> + Send + 'static,
    T: Send + 'static,
{
    let path = library.db_path.clone();
    tauri::async_runtime::spawn_blocking(move || task(&mut db::open(&path)?))
        .await
        .map_err(|e| db::DbError::Io(io::Error::other(e.to_string())))?
}

/// "song.flac" is written as "song.flac.part" first.
fn part_path(path: &Path) -> PathBuf {
    let mut name = path.file_name().unwrap_or_default().to_os_string();
    name.push(".part");
    path.with_file_name(name)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("parlo-offline-test-{}-{name}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        dir
    }

    #[test]
    fn moving_the_base_brings_every_account_folder() {
        let (from, to) = (temp_dir("from"), temp_dir("to"));
        fs::create_dir_all(from.join("alice")).unwrap();
        fs::write(from.join("alice").join("a.flac"), b"123").unwrap();
        fs::create_dir_all(from.join("bob")).unwrap();
        move_children(&from, &to).unwrap();
        assert_eq!(fs::read(to.join("alice").join("a.flac")).unwrap(), b"123");
        assert!(to.join("bob").is_dir());
        assert!(!from.join("alice").exists());
        let _ = fs::remove_dir_all(&from);
        fs::remove_dir_all(&to).unwrap();
    }

    #[test]
    fn free_space_is_read_from_the_nearest_existing_folder() {
        let missing = std::env::temp_dir().join("parlo-does-not-exist").join("deeper");
        assert!(free_space(&missing).is_some());
    }
}
