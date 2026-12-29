# A Real Asset Library

A desktop app for people who work with 3D assets. It finds the models, textures, HDRIs, sounds and scenes in your
folders, puts the textures of a material together, says what is inside of models, finds duplicates, and lets you browse,
search and filter all of it. Favorites, tags, notes, collections and projects keep it in order. Connect a project of A Real
Engine, Unity or Unreal, or a folder for Blender, and the app prepares models, materials, textures and skies and imports
them into it. Your files stay where they are and are never changed.

![The library: models, materials, skies and sounds as pictures, with the details of a brazier on the right](docs/pictures/browse.webp)

<table>
  <tr>
    <td width="50%" valign="top"><img src="docs/pictures/viewer.webp" alt="A horse that walks, lit by a sky out of the library"><br>Look at models with their animations, in the light of your own skies</td>
    <td width="50%" valign="top"><img src="docs/pictures/material.webp" alt="Cobblestones on a sphere"><br>See a set of textures as the material that it makes</td>
  </tr>
  <tr>
    <td width="50%" valign="top"><img src="docs/pictures/import.webp" alt="The check before an import into A Real Engine"><br>Before an import, read what will happen to each asset</td>
    <td width="50%" valign="top"><img src="docs/pictures/light.webp" alt="A project in the light theme, with the tags, note and maps of a material"><br>Projects, tags and notes, also in a light theme</td>
  </tr>
</table>

Phases 1 to 6 of 8 are done. What comes next is in [docs/roadmap.md](docs/roadmap.md).

## Get it

[Download the newest release](https://github.com/sysoutch/A-Real-Asset-Library/releases/latest) for Windows 10 and 11, or for
Linux as `.deb` or AppImage. The installer is not signed yet, so Windows may warn about an unknown publisher.

## Build it

You need Node 22 or newer, Rust 1.85 or newer, and

- on Windows the C++ build tools of Visual Studio
- on Linux [what Tauri needs](https://v2.tauri.app/start/prerequisites/#linux)

```sh
npm install
npm run tauri dev      # with live reload
npm run tauri build    # the app and its installer, in target/release/bundle
```

## Test it

```sh
cargo test             # scanning, grouping, materials, models, duplicates, search, tags, collections, imports
npm test               # formatting, folder trees, camera of the viewer
npm run typecheck
```

The tests with Blender and Unreal run where those are installed, and take a few seconds each.

Set `ASSET_LIBRARY_DATA` to a folder to run with a separate database, for example to try something without touching your own
libraries. Without it, the data is in `%LOCALAPPDATA%\ch.sysout.arealassetlibrary`, on Linux in
`~/.local/share/ch.sysout.arealassetlibrary`.

## Release it

`.github/workflows/release.yml` tests the app, builds it for Windows and Linux, installs and starts both, and puts them on
GitHub. The version is in `Cargo.toml`, `package.json` and `src-tauri/tauri.conf.json`.

- To look first: Actions, Release, Run workflow. That makes a draft that only the owner sees. Publish it
  on GitHub when it is right.
- To publish at once: push a tag that names the version, such as `git tag v0.1.0` and `git push origin v0.1.0`.

## Keys

| Key | Does |
| --- | --- |
| Ctrl F | Search |
| Arrows, Page up, Page down, Home, End | Move through the assets, with Shift to select |
| Ctrl A, Esc | Select all, select nothing |
| Space, Enter | Look at a picture, model or material large; Enter opens other files in their program |
| In the viewer: F, W, G, B, T | Show all of it, wireframe, grid, skeleton, turn around |
| F, T | Favorite, tags of what is selected |
| Ctrl C | Copy the paths |
| F5 | Scan all folders |
| Ctrl B, Ctrl I, Ctrl , | Sidebar, details, settings |

## Where things are

| Folder | Contents |
| --- | --- |
| `crates/asset_library_core` | Database, scanning, identification, search, thumbnails. Knows nothing about the window or any engine |
| `crates/asset_library_integrations` | Other programs: finding them, preparing assets, importing |
| `src-tauri` | The window, the commands for the interface, watching folders |
| `src` | The interface, in React |
| `docs` | [Architecture](docs/architecture.md), [database](docs/database.md), [integrations](docs/integrations.md), [A Real Engine](docs/a-real-engine.md), [roadmap](docs/roadmap.md) |

## License

[MIT](LICENSE). Icons are from Phosphor (MIT), the marks of the programs from Simple Icons (CC0). Names and logos of other
programs belong to their owners. The libraries and fonts that the app uses have their own licenses.

The models, sprites and sounds in the pictures are from [A Real Engine](https://github.com/sysoutch/A-Real-Engine) and its
[free assets](https://github.com/sysoutch/A-Real-Engine-Assets).
