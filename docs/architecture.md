# Architecture

A Real Asset Library is a desktop app that keeps an index of 3D assets on the user's disks. The files stay where they
are. Everything that the app knows lives in its own database, which can be deleted and built again from the files.

```
┌ React (src/) ──────────────────────────────────────────────┐
│ views and components → stores → api.ts (typed commands)    │
└───────────────┬─────────────────▲──────────────────────────┘
     commands   │                 │ events, thumb:// and model://
┌ src-tauri ────▼─────────────────┴──────────────────────────┐
│ commands, events, jobs, picture protocol, window           │
└───────────────┬────────────────────────────────────────────┘
┌ crates/asset_library_core ─────────────────────────────────┐
│ libraries  scan  identify  assets (search)  thumbs  watch  │
│ SQLite + FTS5                                              │
└───────────────▲────────────────────────────────────────────┘
┌ crates/asset_library_integrations ─────────────────────────┐
│ trait Program ← a_real_engine, blender, unity, unreal …    │
└────────────────────────────────────────────────────────────┘
```

Rules that keep it modular:

- `asset_library_core` has no Tauri and no engine names in it. It is tested with `cargo test`, without a window.
- `src-tauri` has no logic of its own. A command opens the database, calls the core and returns the answer.
- Integrations depend on the core, never the other way round.
- The interface reaches the backend only through `src/lib/api.ts`.

## Folders

```
crates/asset_library_core/  the core
  migrations/              SQL, one file per schema version
  src/formats.rs           table of known formats, and how their first bytes look
  src/identify.rs          file → format, category, picture size, references
  src/models/              what is inside of glTF, FBX, OBJ, STL, PLY and BLEND
  src/maps.rs              names of textures → what they are for
  src/materials.rs         corrections of materials by hand
  src/copies.rs            files with the same content
  src/scan/                walking, comparing, storing, grouping
  src/libraries.rs         libraries and their folders
  src/assets.rs            lists, search, counts, details
  src/marks.rs             favorites, tags, notes
  src/collections.rs       collections and projects
  src/export.rs            copying assets into a new folder
  src/pictures.rs          opening pictures of any kind
  src/thumbs.rs            pictures from pictures, with a cache
  src/psd.rs               the flat picture in Photoshop files
  src/locate.rs            which file a model means
  src/measured.rs          what the viewer finds out about models
  src/unity.rs             materials of Unity packs, only read
  src/watch.rs             changes on disk
  tests/                   whole scans of real folders
crates/asset_library_integrations/  other programs, see integrations.md
src-tauri/                 the app
src/                       the interface
  components/ui/           shadcn/ui parts, in the app's own look
  features/                sidebar, browser, inspector, organize, programs, dialogs, viewer
  viewer/                  three.js: opening, light, camera, materials, stills
  stores/  lib/
docs/
```

## Scanning

A **library** has a name and any number of **folders**. A scan works on one folder:

1. **Walk** it. Hidden folders, `node_modules`, `$RECYCLE.BIN` and the like are skipped, links are not followed (they can
   go in circles). A folder that cannot be read is written down and the walk goes on.
2. **Compare** size and time of change with the database. What is the same is not opened again. This makes the second scan fast.
3. **Identify** new and changed files on all cores but one: format by ending, checked against the first bytes;
   width and height from the header; files that it refers to (glTF buffers and images, OBJ → MTL → images).
4. **Store** in batches. Each batch is one transaction, so stopping a scan keeps what was found and never leaves half a file.
5. **Mark missing**. Files that are gone stay in the index, marked, so that tags and collections survive an
   unplugged disk. Files below a folder that could not be read are left as they were. If the whole folder is gone,
   it is marked offline and nothing else changes.
6. **Group** files into assets, and renew the search index.

A file that was moved or renamed inside of its folder is recognized by its size and time of change, so its asset keeps
tags, notes and collections. If several files fit, it counts as a new one.

Scans run one after the other in a thread of their own, report progress ten times a second and can be stopped. Folders are
watched while the app runs, and a change starts the same scan two seconds after it got quiet.

### From files to assets

An asset has one **primary file** and any number of others with a role (buffer, texture, material). Files belong
together when one names the other. An asset is recognized again by its primary file, so ids stay the same between scans.

Textures that no model needs can make a **material**. `maps.rs` reads from a name what a texture is for, and
what is left of the name is the name of the material: `Bark_1_Normal.png` and `Bark_1_AO.png` are "Bark_1". Two pictures
are only a material if at least one of them makes no sense alone, so a sprite with its mask stays two textures. What
the user says goes before names. The base color is the primary file. If it changes, the material keeps its id. Textures that become a material hand their
tags, notes and collections over to it.

### Duplicates

After each scan, files that share their size with another get a sample of three places. Those with the same sample
are read whole (BLAKE3). A library without duplicates so costs next to nothing. A material counts as a duplicate only if
all of its maps are.

## Interface

- The list of assets is a list of ids, already filtered and sorted by SQLite. Rows are fetched for what is on the
  screen. Fifty thousand ids are about 300 KB, and selecting a range needs no question to the backend.
- The grid is virtual: only visible tiles exist.
- Pictures come through a protocol of their own (`thumb://`), made on demand, cached on disk, with a limit on how many are
  made at once.

- Assets are dragged onto collections by following the pointer (`browser/drag.tsx`). On Windows a webview either takes
  files from outside or has the dragging of the browser, and the first one is needed for adding folders.

## Viewer

- Models that A Real Engine wrote look along -Z, so `faceFront` turns them around for the viewer and
  the pictures. The file stays as it is, and imports do not know about it.
  Where that is wrong, the user turns a model with a button, which the table `turned` remembers.
- Models are opened by three.js from `model://<folder>/<path>`. That protocol only serves files that a scan has found, from
  inside of the folder. A texture that is not where the model says is looked for by name (`locate.rs`), nearest first.
- FBX files from Unity packs often name no textures. `unity.rs` follows the `.meta` file next to the model to its `.mat`
  and on to the textures, and the viewer uses that material.
- `open.ts` makes all formats alike: one kind of material, no lights, only the highest level of detail, no collision shapes.
- `material.ts` puts occlusion, roughness and metal from whichever channels they are in into the one texture that
  three.js wants. Its table is the twin of `Map::parts` in `maps.rs`.
- **Stills** for the tiles are drawn in up to two workers, what was asked for last comes first. The picture goes into the
  cache, and what was measured (size, triangles) fills gaps in the index. A file that cannot be opened is remembered, so
  that it is not tried again until it changes.
- `stage.ts` draws only when something changes. Everything is shown in meters if the file says its unit.

## Errors

The core has one error type with a **kind** and a sentence for people. Commands pass both on. Problems with single files never
stop a scan: they are counted and listed.

## AI, later

A `Embedder` trait (text or picture → vector) with a local model behind it, off until switched on. Vectors go into
`embeddings` with the name of their model, so that changing the model does not mix them. Nothing else depends on it.

## Dependencies and limits

| Part | Choice | Limit |
| --- | --- | --- |
| Shell | Tauri 2 | Uses WebView2 on Windows. Version 3 is in alpha and not used |
| Database | SQLite, bundled, WAL | One writer at a time, so writes are short |
| Search | FTS5 with prefixes | Finds beginnings of words in names, folders and formats, and any part of a name, a tag or a note. `BrickWall_02` is split into its words first |
| Pictures | `image` crate | Of PSD the flat picture with 8 or 16 bits. No SVG, KTX2, HEIC. No DDS with BC7. They are listed without a picture |
| Watching | `notify` | Network drives often do not report changes. Rescan works everywhere |
| USD, BLEND, FBX | FBX is counted, of BLEND the version and the picture inside are read, USD is measured by the viewer | No open Rust reader is complete. BLEND files cannot be turned around in the viewer, that needs an installed Blender |
| glTF compressed with Draco or KTX2 | Viewer can, some engines cannot | Decided by each integration |

## Safety

- The app never writes to, moves or deletes the user's files. Removing a library removes the index only.
- "Copy to a folder" always makes a new folder. If it is stopped or fails, only what it wrote itself is removed.
- An import only writes into the folder of a connected project. It writes new files, and replaces only those that the app
  wrote itself, after the user said so. If it fails, the project is as before.
- Nothing is sent anywhere. There is no account and no telemetry.
