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

use std::collections::HashSet;
use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard};

use tauri::{AppHandle, Emitter, Manager};

use crate::db::{self, downloads, items};
use crate::downloads::naming;
use crate::state::{ActiveLibrary, AppState};
use crate::subsonic::SubsonicError;

pub const DOWNLOADS_CHANGED_EVENT: &str = "downloads-changed";
/// Files downloaded at the same time, so playback keeps its bandwidth.
const WORKERS: usize = 2;

#[derive(Default)]
struct Work {
    /// Database of the library the workers serve. Signing in to another one
    /// makes the old workers stop.
    library: Option<PathBuf>,
    workers: usize,
    /// Songs a worker is downloading.
    running: HashSet<String>,
    /// Songs that failed since the last reconcile: tried again on the next.
    failed: HashSet<String>,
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

    /// Makes the folder match the books: deletes what no download needs and
    /// downloads what is missing. Call after any change to the downloads and
    /// once the library is active.
    pub fn reconcile(self: &Arc<Self>) {
        let this = Arc::clone(self);
        tauri::async_runtime::spawn(async move { this.reconcile_now().await });
    }

    async fn reconcile_now(self: Arc<Self>) {
        let Some(library) = self.app.state::<Arc<AppState>>().active() else { return };
        self.delete_unwanted(&library).await;
        let wanted = {
            let mut work = self.lock();
            if work.library.as_ref() != Some(&library.db_path) {
                *work = Work { library: Some(library.db_path.clone()), ..Work::default() };
            }
            work.failed.clear();
            let wanted = WORKERS.saturating_sub(work.workers);
            work.workers += wanted;
            wanted
        };
        for _ in 0..wanted {
            let this = Arc::clone(&self);
            let library = library.clone();
            tauri::async_runtime::spawn(async move { this.work(library).await });
        }
        self.emit_changed();
    }

    async fn work(self: Arc<Self>, library: ActiveLibrary) {
        loop {
            let missing = blocking(&library, |conn| downloads::missing_songs(conn)).await.unwrap_or_default();
            // `Err(last)`: nothing left for this worker; `last` if it was the
            // last one running.
            let next = {
                let mut work = self.lock();
                let mine = work.library.as_ref() == Some(&library.db_path);
                let next = if mine {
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
                        self.delete_unwanted(&library).await;
                        self.emit_changed();
                    }
                    return;
                }
            };

            let result = self.download(&library, &next).await;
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

    /// Downloads one song's original file (`download`, never converted) and
    /// records it.
    async fn download(&self, library: &ActiveLibrary, song_id: &str) -> Result<(), String> {
        let id = song_id.to_owned();
        let song = blocking(library, move |conn| items::save_songs(conn, &[id]))
            .await
            .map_err(|e| e.to_string())?
            .pop();
        let extension = song.as_ref().map(naming::extension).unwrap_or_else(|| "bin".into());
        let file_name = downloads::file_name(song_id, Some(&extension));
        let dir = library.downloads_dir();
        fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
        let path = dir.join(&file_name);

        let mut response = library.client.download(song_id).await.map_err(|e| e.to_string())?;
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
    async fn delete_unwanted(&self, library: &ActiveLibrary) {
        let dir = library.downloads_dir();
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

    fn emit_changed(&self) {
        if let Err(error) = self.app.emit(DOWNLOADS_CHANGED_EVENT, ()) {
            log::warn!("offline: could not send the change: {error}");
        }
    }
}

/// The local file of a song, if it was downloaded and is still on disk
/// (spec 10.4). A file gone from the folder is forgotten, so it is
/// downloaded again.
pub fn local_file(library: &ActiveLibrary, conn: &rusqlite::Connection, song_id: &str) -> Option<PathBuf> {
    let file = downloads::downloaded_file(conn, song_id).ok()??;
    let path = library.downloads_dir().join(&file.file_name);
    if path.is_file() {
        return Some(path);
    }
    let _ = downloads::forget_download(conn, song_id);
    None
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
