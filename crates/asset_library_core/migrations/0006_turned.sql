-- Models that the user turned around, because they showed their back. Only the view
-- and the picture turn, the file stays as it is.
CREATE TABLE turned (asset_id INTEGER PRIMARY KEY REFERENCES assets ON DELETE CASCADE);
