-- The playlist's `changed` date when its songs were last read for its
-- download (spec 10.2): a light sync reads again only the downloaded
-- playlists whose date moved.
ALTER TABLE download_items ADD COLUMN changed TEXT;
