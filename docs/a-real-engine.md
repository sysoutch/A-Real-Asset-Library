# A Real Engine: what it can do for an asset library

Researched on 2026-12-28 against version 0.6.0. Sources: the guides on <https://arealengine.com/docs/>, the
[source code](https://github.com/sysoutch/A-Real-Engine) (MIT) and an installation of 0.6.0 on Windows.
Each fact says where it comes from:

- **Documented**: in the public guides. Safe to build on.
- **Source**: only seen in the code. May change without notice, so use it read-only and expect it to be missing.

## How another program can work with it

| Way | State | Use for the app |
| --- | --- | --- |
| Files in the project folder | Documented: "Scripts, models, images and sounds are ordinary files … the editor notices" | The main way. Works with the editor closed |
| MCP server `real_mcp --project <folder>` over standard input and output | Documented, for "any program that speaks the Model Context Protocol" | Only for testing. The editor notices new files by itself, so an import does not need it |
| `real_editor <project folder>` | Documented in the usage text | "Open in A Real Engine" |
| `real_editor --export …` | Documented | Not needed |
| `arealengine://library/<entry>` links | Documented | Only shows things of the engine's own library. No use for imports |
| Plugin API of the editor | None | |
| Command line import | None | |
| The TCP port and key behind `real_mcp` | Source, internal | **Never use directly.** Go through `real_mcp` |

## Finding installations and projects

| What | Where | State |
| --- | --- | --- |
| Installation | Uninstall key `{994E010A-CE74-4763-9A1A-8320861F4D9A}_is1`, usually `%LOCALAPPDATA%\Programs\A Real Engine` | Source (installer script) |
| Programs | `real_editor.exe`, `real_player.exe`, `real_mcp.exe` side by side | Documented |
| A project | Any folder with a `project.ron` in it | Documented |
| Recent projects | `%APPDATA%\RealEngine\recent.ron`, a list of folders | Source. Read only, and connecting a folder by hand must always work |
| Usual project folder | `Documents\A Real Engine` | Source |

## Where files go

The editor's own import sorts by kind. The app follows the same folders, with an optional subfolder. An asset is named
by its path inside the project, such as `images/brick.png`, so **moving a file breaks what refers to it**.

| Folder | Files |
| --- | --- |
| `images` | `.png`, `.jpg`, `.jpeg` |
| `models` | `.glb` (a `.gltf` is packed into one `.glb` on import) |
| `materials` | `.material.ron` |
| `sounds` | `.wav`, `.ogg`, `.mp3`, `.flac` |
| `fonts`, `scripts`, `shaders` | `.ttf` `.otf`, `.lua` `.js` `.ts` `.cs`, `.wgsl` |

The editor never replaces a file on import. It writes `name 2.png` instead. The app does the same unless the user
picks "replace" for a file that the app itself imported.

## Models

Documented in the models guide, "What is read", and checked in `real_engine/src/model.rs`.

| Topic | Rule |
| --- | --- |
| Format | Only glTF 2.0. FBX, OBJ, STL, USD and BLEND become GLB through Blender, if it is installed |
| Units | Meters, Y up, as glTF says |
| Read | Meshes, names, hierarchy, bones, animations, vertex colors, metal/rough materials |
| Not read | Shape keys, lights, cameras |
| Refused | Any required extension that it does not know, such as Draco, meshopt or KTX2 |
| Images inside | PNG and JPEG only |
| Texture coordinates | One set per mesh. A map on another set than the main texture is dropped |
| Extensions used | `KHR_materials_emissive_strength`, `…_unlit`, `…_transmission` (only hinted at), `…_pbrSpecularGlossiness` (partly), `KHR_texture_transform` |
| Low-poly partner | `tree_low.glb` next to `tree.glb`, with the same number of parts, is used for far trees |
| Missing scene | A file without a scene is refused |

## Materials

A `.material.ron` is a [RON](https://github.com/ron-rs/ron) file. All fields can be left out. Checked in
`real_runtime/src/material.rs`; the fields are also what `material_get` shows. For a PBR set:

```ron
(
    color: (1, 1, 1, 1),
    // Metallic, roughness, normal strength, occlusion strength. They multiply the maps.
    params: (1, 1, 1, 1),
    texture: Some("images/brick.png"),
    normal_texture: Some("images/brick_normal.png"),
    surface_texture: Some("images/brick_surface.png"),
    height_texture: Some("images/brick_height.png"),
    // The second number is the depth of the heights in meters.
    extra: (0, 0.012, 0, 0),
)
```

| Map in the library | In the engine | What preparation has to do |
| --- | --- | --- |
| Base color | `texture` | Convert to PNG or JPEG |
| Normal | `normal_texture` | Green points up (OpenGL). Flip green for DirectX maps |
| Occlusion, roughness, metallic | `surface_texture` | Pack into one image: red, green, blue. Missing ones are white, and `params` holds the number instead |
| Height, displacement | `height_texture` | White is high. Not together with a shader file. Depth has to be asked for, files do not say it |
| Emission | `emissive_texture` | `emissive` must be set as well, it multiplies the map and is black otherwise |
| Opacity | Alpha of `texture` | Merge into the base color, then `transparency: Cutout(0.5)` or `Blend` |
| Glossiness | | Invert into roughness |
| Specular | **Not supported** | Warn. The information is lost |

Colors in the file are linear, not sRGB.

## Environments

**There is no HDR import.** No `.hdr` or `.exr` is read. A scene's sky has a **Picture** field that takes an ordinary
image, twice as wide as high (documented, landscape guide), and lights the scene from it. So an HDRI can be brought in as a
tone-mapped PNG or JPEG, with a warning that the range of brightness is lost and the sun will light less strongly.
The app puts the image into the project and says where it is. Choosing it as the sky stays with the user.

## Limits that shape the integration

1. The app writes `images`, `models`, `materials` and `sounds`, and nothing else. It does not touch scenes, prefabs,
   `project.ron` or the `.editor` folder.
2. "Is this already in the project?" cannot be asked of the engine. The app keeps the hash of the source and of what it
   wrote in its own database.
3. If the hash of the project's file differs from what the app wrote, somebody changed it. An update then has to ask.
4. The engine is young and changes quickly. The integration checks the version and names the newest one that it was
   tested with.
5. Linux has no installer key. There, `real_editor` is found if it can be started by name, or else the user chooses it.

## Tried

On 2026-12-29 with version 0.6.0 and a copy of its game "Coin rush": 4 models (one of them a glTF in several files), 5
materials with 2 to 7 maps, 2 skies (HDR and EXR) and a sound were imported. The editor listed all 28 files, and showed the
models, the materials on cubes and the sky in a scene without a message in its console.
