CREATE TABLE libraries (
    id INTEGER PRIMARY KEY,
    name TEXT NOT NULL UNIQUE COLLATE NOCASE,
    created_at INTEGER NOT NULL
);

-- A folder on disk that belongs to a library.
CREATE TABLE roots (
    id INTEGER PRIMARY KEY,
    library_id INTEGER NOT NULL REFERENCES libraries ON DELETE CASCADE,
    path TEXT NOT NULL,
    state TEXT NOT NULL DEFAULT 'new' CHECK (state IN ('new', 'ready', 'offline')),
    scanned_at INTEGER,
    UNIQUE (library_id, path)
);

-- Paths are relative to the root and always use '/'. Times are milliseconds since 1970.
CREATE TABLE files (
    id INTEGER PRIMARY KEY,
    root_id INTEGER NOT NULL REFERENCES roots ON DELETE CASCADE,
    path TEXT NOT NULL,
    size INTEGER NOT NULL,
    modified INTEGER NOT NULL,
    format TEXT NOT NULL,
    content TEXT NOT NULL CHECK (content IN ('ok', 'unchecked', 'mismatch', 'empty', 'unreadable', 'cloud')),
    width INTEGER,
    height INTEGER,
    missing INTEGER NOT NULL DEFAULT 0,
    added_at INTEGER NOT NULL,
    UNIQUE (root_id, path)
);

-- What a file says it needs, also if that does not exist.
CREATE TABLE file_refs (
    file_id INTEGER NOT NULL REFERENCES files ON DELETE CASCADE,
    path TEXT NOT NULL,
    PRIMARY KEY (file_id, path)
) WITHOUT ROWID;

CREATE TABLE assets (
    id INTEGER PRIMARY KEY,
    root_id INTEGER NOT NULL REFERENCES roots ON DELETE CASCADE,
    file_id INTEGER NOT NULL UNIQUE REFERENCES files ON DELETE CASCADE,
    name TEXT NOT NULL,
    folder TEXT NOT NULL,
    format TEXT NOT NULL,
    found_kind TEXT NOT NULL,
    chosen_kind TEXT,
    kind TEXT NOT NULL GENERATED ALWAYS AS (COALESCE(chosen_kind, found_kind)) STORED,
    size INTEGER NOT NULL,
    file_count INTEGER NOT NULL,
    width INTEGER,
    height INTEGER,
    modified INTEGER NOT NULL,
    missing INTEGER NOT NULL DEFAULT 0,
    lost_refs INTEGER NOT NULL DEFAULT 0,
    added_at INTEGER NOT NULL
);
CREATE INDEX assets_kind ON assets (kind);
CREATE INDEX assets_place ON assets (root_id, folder);
CREATE INDEX assets_name ON assets (name COLLATE NOCASE);
CREATE INDEX assets_added ON assets (added_at);

CREATE TABLE asset_files (
    asset_id INTEGER NOT NULL REFERENCES assets ON DELETE CASCADE,
    file_id INTEGER NOT NULL REFERENCES files ON DELETE CASCADE,
    role TEXT NOT NULL,
    PRIMARY KEY (asset_id, file_id)
) WITHOUT ROWID;
CREATE INDEX asset_files_file ON asset_files (file_id);

CREATE VIRTUAL TABLE asset_search USING fts5 (
    name, folder, format,
    tokenize = 'unicode61 remove_diacritics 2',
    prefix = '2 3'
);
CREATE TRIGGER assets_deleted AFTER DELETE ON assets BEGIN
    DELETE FROM asset_search WHERE rowid = old.id;
END;

CREATE TABLE scans (
    id INTEGER PRIMARY KEY,
    root_id INTEGER NOT NULL REFERENCES roots ON DELETE CASCADE,
    started_at INTEGER NOT NULL,
    finished_at INTEGER NOT NULL,
    outcome TEXT NOT NULL,
    added INTEGER NOT NULL,
    changed INTEGER NOT NULL,
    missing INTEGER NOT NULL,
    unchanged INTEGER NOT NULL,
    problems INTEGER NOT NULL
);
CREATE INDEX scans_root ON scans (root_id, id);

CREATE TABLE scan_problems (
    scan_id INTEGER NOT NULL REFERENCES scans ON DELETE CASCADE,
    path TEXT NOT NULL,
    message TEXT NOT NULL
);
CREATE INDEX scan_problems_scan ON scan_problems (scan_id);

CREATE TABLE settings (key TEXT PRIMARY KEY, value TEXT NOT NULL) WITHOUT ROWID;
