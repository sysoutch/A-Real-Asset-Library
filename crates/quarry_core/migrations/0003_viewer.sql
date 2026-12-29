-- What the viewer measured on a model, where the file itself does not say it. Kept
-- apart from `models`, so that reading the file again does not lose it.
CREATE TABLE measured (
    file_id INTEGER PRIMARY KEY REFERENCES files ON DELETE CASCADE,
    -- The time of change of the file that was measured.
    modified INTEGER NOT NULL,
    triangles INTEGER,
    vertices INTEGER,
    meshes INTEGER,
    materials INTEGER,
    animations INTEGER,
    bones INTEGER,
    size_x REAL,
    size_y REAL,
    size_z REAL,
    in_meters INTEGER NOT NULL DEFAULT 0
);
