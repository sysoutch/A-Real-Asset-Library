-- What the user says about assets. All of it hangs on the asset, which keeps its id
-- when it is scanned again, moved or gone for a while.

CREATE TABLE favorites (
    asset_id INTEGER PRIMARY KEY REFERENCES assets ON DELETE CASCADE,
    added_at INTEGER NOT NULL
);

CREATE TABLE notes (
    asset_id INTEGER PRIMARY KEY REFERENCES assets ON DELETE CASCADE,
    text TEXT NOT NULL
);

CREATE TABLE tags (id INTEGER PRIMARY KEY, name TEXT NOT NULL UNIQUE COLLATE NOCASE);

CREATE TABLE asset_tags (
    asset_id INTEGER NOT NULL REFERENCES assets ON DELETE CASCADE,
    tag_id INTEGER NOT NULL REFERENCES tags ON DELETE CASCADE,
    PRIMARY KEY (asset_id, tag_id)
) WITHOUT ROWID;
CREATE INDEX asset_tags_tag ON asset_tags (tag_id);

-- A project is a collection at the top that stands for something the user makes. An
-- engine project is connected to it from a table of its own.
CREATE TABLE collections (
    id INTEGER PRIMARY KEY,
    parent_id INTEGER REFERENCES collections ON DELETE CASCADE,
    name TEXT NOT NULL,
    is_project INTEGER NOT NULL DEFAULT 0,
    note TEXT NOT NULL DEFAULT '',
    created_at INTEGER NOT NULL,
    CHECK (NOT is_project OR parent_id IS NULL)
);
CREATE UNIQUE INDEX collections_name
    ON collections (COALESCE(parent_id, 0), is_project, name COLLATE NOCASE);
CREATE INDEX collections_parent ON collections (parent_id);

CREATE TABLE collection_assets (
    collection_id INTEGER NOT NULL REFERENCES collections ON DELETE CASCADE,
    asset_id INTEGER NOT NULL REFERENCES assets ON DELETE CASCADE,
    added_at INTEGER NOT NULL,
    PRIMARY KEY (collection_id, asset_id)
) WITHOUT ROWID;
CREATE INDEX collection_assets_asset ON collection_assets (asset_id);
