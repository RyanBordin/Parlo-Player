-- Downloads kept inside the app for offline listening (spec 10).
--
-- What the user asked to download (download_items) is kept apart from the
-- files on disk (downloads). Each item lists the songs it holds
-- (download_item_songs); a file is wanted while at least one item holds its
-- song, and deleted once none does (spec 10.2).
--
-- download_item_songs is this app's own copy of each item's songs, updated
-- only from fresh server data: a full rebuild of the library tables must
-- never make the app delete downloads.

CREATE TABLE download_items (
    kind     TEXT NOT NULL,                   -- song / album / playlist / favorites
    item_id  TEXT NOT NULL,                   -- '' for favorites
    added_at INTEGER NOT NULL,                -- Unix seconds
    PRIMARY KEY (kind, item_id)
);

CREATE TABLE download_item_songs (
    kind    TEXT NOT NULL,
    item_id TEXT NOT NULL,
    song_id TEXT NOT NULL,
    PRIMARY KEY (kind, item_id, song_id)
);

CREATE INDEX download_item_songs_song_id ON download_item_songs (song_id);

-- One row per file saved, named by the song ID (spec 10.3).
CREATE TABLE downloads (
    song_id       TEXT PRIMARY KEY NOT NULL,
    file_name     TEXT NOT NULL,              -- relative to the downloads folder
    size          INTEGER NOT NULL,           -- bytes
    suffix        TEXT,                       -- format of the file saved: flac, opus, ...
    downloaded_at INTEGER NOT NULL            -- Unix seconds
);
