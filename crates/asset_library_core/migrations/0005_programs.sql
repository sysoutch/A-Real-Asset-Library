-- Projects of other programs, such as game engines, and what was imported into them.
-- Which programs there are is not known here. `asset_library_integrations` reads and writes this.

-- Each belongs to a project of the user, which can have several.
CREATE TABLE connections (
    id INTEGER PRIMARY KEY,
    collection_id INTEGER NOT NULL REFERENCES collections ON DELETE CASCADE,
    program TEXT NOT NULL,
    path TEXT NOT NULL COLLATE NOCASE,
    name TEXT NOT NULL,
    -- The settings of the last import, as JSON.
    options TEXT NOT NULL DEFAULT '{}',
    added_at INTEGER NOT NULL,
    UNIQUE (program, path)
);
CREATE INDEX connections_collection ON connections (collection_id);

CREATE TABLE imports (
    id INTEGER PRIMARY KEY,
    connection_id INTEGER NOT NULL REFERENCES connections ON DELETE CASCADE,
    asset_id INTEGER NOT NULL REFERENCES assets ON DELETE CASCADE,
    imported_at INTEGER NOT NULL,
    UNIQUE (connection_id, asset_id)
);
CREATE INDEX imports_asset ON imports (asset_id);

-- What the files were like, to tell later whether they changed.
CREATE TABLE import_files (
    import_id INTEGER NOT NULL REFERENCES imports ON DELETE CASCADE,
    -- 0 for a file of the library with its full path, 1 for one in the project, below it.
    written INTEGER NOT NULL,
    path TEXT NOT NULL,
    -- What a written file is for, so that an update writes to the same place.
    slot TEXT NOT NULL,
    size INTEGER NOT NULL,
    modified INTEGER NOT NULL,
    hash BLOB NOT NULL,
    PRIMARY KEY (import_id, written, path)
) WITHOUT ROWID;

-- Outlives the assets.
CREATE TABLE import_history (
    id INTEGER PRIMARY KEY,
    connection_id INTEGER NOT NULL REFERENCES connections ON DELETE CASCADE,
    asset_name TEXT NOT NULL,
    -- 'imported', 'updated' or 'failed'.
    what TEXT NOT NULL,
    -- The files, or what went wrong.
    detail TEXT NOT NULL,
    at INTEGER NOT NULL
);
CREATE INDEX import_history_connection ON import_history (connection_id, at);
