-- With which version of the reader a file was read. An older one reads it again.
ALTER TABLE files ADD COLUMN reader INTEGER NOT NULL DEFAULT 0;
-- Files were stored, but not all of them are put together into assets yet.
ALTER TABLE roots ADD COLUMN unsorted INTEGER NOT NULL DEFAULT 1;
-- For finding copies. Only files that share their size with another have a sample
-- (start, middle and end), and only those that share it too have the hash of all.
ALTER TABLE files ADD COLUMN sample BLOB;
ALTER TABLE files ADD COLUMN hash BLOB;
CREATE INDEX files_size ON files (size);
CREATE INDEX files_hash ON files (hash) WHERE hash IS NOT NULL;

-- Set for materials made of texture maps: folder and common part of the names.
ALTER TABLE assets ADD COLUMN set_key TEXT;

-- What is inside of a model. NULL is "not known".
CREATE TABLE models (
    file_id INTEGER PRIMARY KEY REFERENCES files ON DELETE CASCADE,
    triangles INTEGER,
    vertices INTEGER,
    meshes INTEGER,
    materials INTEGER,
    textures INTEGER,
    animations INTEGER,
    bones INTEGER,
    morphs INTEGER,
    -- Width, height and depth, in meters if the format says so.
    size_x REAL,
    size_y REAL,
    size_z REAL,
    in_meters INTEGER NOT NULL DEFAULT 0,
    made_with TEXT,
    -- Extensions of glTF, separated by spaces.
    extensions TEXT NOT NULL DEFAULT '',
    required TEXT NOT NULL DEFAULT '',
    -- The file has a picture of itself inside.
    picture INTEGER NOT NULL DEFAULT 0
);
CREATE INDEX models_triangles ON models (triangles);

-- The textures of a material, and what each is for.
CREATE TABLE texture_maps (
    asset_id INTEGER NOT NULL REFERENCES assets ON DELETE CASCADE,
    file_id INTEGER NOT NULL REFERENCES files ON DELETE CASCADE,
    map TEXT NOT NULL,
    by_hand INTEGER NOT NULL DEFAULT 0,
    PRIMARY KEY (asset_id, file_id)
) WITHOUT ROWID;
CREATE INDEX texture_maps_map ON texture_maps (map, asset_id);

-- What the user said about a texture. Goes before what its name says, in each scan.
CREATE TABLE map_choices (
    file_id INTEGER PRIMARY KEY REFERENCES files ON DELETE CASCADE,
    -- The material it belongs to. NULL is "to none".
    set_key TEXT,
    map TEXT
);
