# Quarry

A desktop app for people who work with 3D assets. It finds the models, textures, HDRIs, sounds and scenes in your
folders, and lets you browse, search and sort them. Your files stay where they are and are never changed.

Phase 1 of 8 is done. What comes next is in [docs/roadmap.md](docs/roadmap.md).

## Run it

You need Node 20 or newer, Rust 1.85 or newer, and on Windows the C++ build tools of Visual Studio.

```sh
npm install
npm run tauri dev      # with live reload
npm run tauri build    # the app and its installer, in target/release/bundle/nsis
```

## Test it

```sh
cargo test             # scanning, identification, grouping, search, thumbnails
npm test               # formatting and folder trees
npm run typecheck
```

Set `QUARRY_DATA` to a folder to run with a separate database, for example to try something without touching your own
libraries. Without it, the data is in `%LOCALAPPDATA%\ch.sysout.quarry`.

## Keys

| Key | Does |
| --- | --- |
| Ctrl F | Search |
| Arrows, Page up, Page down, Home, End | Move through the assets, with Shift to select |
| Ctrl A, Esc | Select all, select nothing |
| Space, Enter | View a picture large; Enter opens other files in their program |
| Ctrl C | Copy the paths |
| F5 | Scan all folders |
| Ctrl B, Ctrl I, Ctrl , | Sidebar, details, settings |

## Where things are

| Folder | Contents |
| --- | --- |
| `crates/quarry_core` | Database, scanning, identification, search, thumbnails. Knows nothing about the window or any engine |
| `src-tauri` | The window, the commands for the interface, watching folders |
| `src` | The interface, in React |
| `docs` | [Architecture](docs/architecture.md), [database](docs/database.md), [integrations](docs/integrations.md), [A Real Engine](docs/a-real-engine.md), [roadmap](docs/roadmap.md) |
