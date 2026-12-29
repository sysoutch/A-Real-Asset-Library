# Database

SQLite with WAL, foreign keys on. `PRAGMA user_version` is the schema version. Each version is one file in
`crates/asset_library_core/migrations`. A table arrives with the phase that uses it, so there are no empty tables that pretend
to be features. The whole plan is here so that later parts fit.

## Now (version 6)

| Table | What it holds |
| --- | --- |
| `libraries` | Name |
| `roots` | A folder of a library: path, whether it can be reached, last scan |
| `files` | One physical file: path below its root, size, time, format, picture size, whether the content fits the ending, whether it is missing |
| `file_refs` | A file names another one (glTF → image), also if that one does not exist |
| `assets` | What the user sees: name, category found, category chosen by the user, primary file, folder, sizes |
| `asset_files` | Which files belong to an asset, and as what. A texture can belong to several |
| `asset_search` | FTS5: words of the name, the folder and the format |
| `scans`, `scan_problems` | Scan history, and files that made trouble |
| `settings` | Key and value |
| `models` | What is inside of a model file: triangles, vertices, materials, animations, bones, size, extensions. Empty is "the file does not say" |
| `measured` | What the viewer found out about a model, for the time of change it had. Fills what `models` leaves empty, also after the next scan |
| `texture_maps` | The textures of a material and what each is for. A packed one has one entry, its channels are in `maps.rs` |
| `map_choices` | What the user said about a texture: which material it belongs to, and as what |
| `favorites`, `notes` | One row for each asset that has it |
| `turned` | Models that the user turned around in the viewer. Only the view and the picture turn |
| `tags`, `asset_tags` | Names, and which assets have them. A tag goes with its last asset |
| `collections` | A tree with names and notes. A project is a collection at the top with `is_project` |
| `collection_assets` | What is directly in a collection. Lists also show what is in those inside |
| `connections` | A project of another program that belongs to a project here: program, folder, name, the settings used last |
| `imports` | An asset is in a connected project, since when |
| `import_files` | What was read and what was written for an import, with size, time and hash. The status is worked out from them |
| `import_history` | What the app did in a project, also with assets that are gone |

`files.sample` and `files.hash` are for duplicates. They are only filled for files that share their size, and then their
sample, with another. `files.reader` says which version of the reader looked at a file, so that a new version reads it again.
`roots.unsorted` is set while files are stored that are not in assets yet.

`assets.kind` is a generated column: the user's choice if there is one, else what was found. Filters use it, and a new scan
never overwrites the user's choice.

## Later

| Phase | Tables |
| --- | --- |
| 7 | `embeddings` (asset, model, kind, vector) |

```
libraries 1─* roots 1─* files *─* assets 1─* texture_maps *─1 files
                                  assets *─* collections, tags
                                  assets *─* connections   (imports 1─* import_files)
```

What programs need is never in columns of `assets`. They refer to it from tables of their own, so an integration can be removed
without touching the library.
