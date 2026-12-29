-- Without it, all maps are read for each file that is forgotten.
CREATE INDEX texture_maps_file ON texture_maps (file_id);
