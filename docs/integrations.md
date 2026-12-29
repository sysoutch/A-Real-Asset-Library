# Integrations

How assets get into other programs. What A Real Engine offers is in [a-real-engine.md](a-real-engine.md).

## One module per program

Each program is a module in `crates/asset_library_integrations` that implements one trait. The core and the interface only know
the trait. A new program is a new module, one line in `all()`, and its sign in `src/features/programs/marks.tsx`.

```rust
pub trait Program {
    fn about(&self) -> &'static About;                  // id, name, newest version it was tried with
    fn installations(&self) -> Vec<Installation>;       // may be empty, never an error
    fn recent(&self) -> Vec<PathBuf>;                   // projects that the program itself remembers
    fn project(&self, path: &Path) -> Result<Found>;    // checks that it is one
    fn plan(&self, item: &Item, options: &Options, names: &mut Names) -> Result<Plan>;
    fn open(&self, program: &Path, project: &Path) -> Command;
    fn shows(&self, format: &Format) -> bool;           // whether it can open a single asset
    // and some with a usual answer: installation_for, helper, unpacks, has_heights, bridge, show
}
```

`plan` only reads and decides. A `Plan` has findings for the user and steps that write one file each. `run.rs` carries out the
steps of all programs the same way. That gives each of them the preview, the way back after a failure, the care for existing
files and the history for free.

| File | Does |
| --- | --- |
| `plan.rs` | `Plan`, `Step`, `Make` (what a file is made from), `Names` (gives out free names, and the old ones for updates) |
| `run.rs` | Writes a plan, or nothing |
| `textures.rs` | The maps of a material one by one, however they are packed |
| `pictures.rs` | Putting channels together, flipping green, finding out what a normal map is made for |
| `gltf.rs` | What a glTF file needs, and packing it into one GLB |
| `convert.rs` | Files that Blender makes |
| `outside.rs` | Running a program in the background, a list of jobs for it, stopping it |
| `openers.rs` | Programs that only open assets |
| `installed.rs` | Finding programs, and their versions from their properties |
| `store.rs` | Connections, imports, statuses, history |
| `import.rs` | All of it in order |

## An import

1. **Connect** a project of a program with a project in the app. Nothing is written into it.
2. **Check**: each asset gets a plan. Findings have a level: *info* (is packed), *loss* (specular is dropped), *blocker*
   (needs Draco).
3. **Show** findings, files and settings. The user confirms. The button says how many files are replaced.
4. **Write**: everything goes to temporary names in the target folder first, then takes its places. If something fails or is
   stopped, the project is as before. Three files are made at a time.
5. **Remember** size, time and hash of what was read and written, and add the asset to the project in the app.

One asset that fails does not stop the others.

### Status of an imported asset

| In the library | In the project | Status | Import again |
| --- | --- | --- | --- |
| Same | Same | Up to date | Left alone |
| Changed | Same | Newer in the library | Updated |
| Same | Changed | Changed in the project | Left alone |
| Changed | Changed | Changed on both sides | Left alone |
| Any | Gone | Removed from the project | Imported |

"Replace" and "Copy" are choices for one import at a time, and are never remembered. A file that the app did not write is
never replaced: a new one gets a number (`brick 2.png`).

### Normal maps

If neither the name nor the user says which way green points, `pictures::green` finds out from the pixels. The slopes of a
real surface fit together (the change of x along y is the change of y along x), and with green upside down they fit with
the opposite sign. It looks at single pixels and at blocks of four, and says nothing if they disagree or if the map is
flat. Then it is taken as OpenGL, with a note.

### Conversions with Blender

What a program cannot read goes through the Blender of the user, in the background, before anything is written into the
project. One Blender does all files of an import. If a file breaks it, that asset fails and a new Blender does the rest.
`scripts/blender.py` opens FBX, OBJ, STL, PLY, DAE, ABC, glTF, USD and BLEND, finds the pictures that they name, gives them
the materials that a Unity pack says, and writes GLB, FBX or BLEND. Without Blender, those assets say so and stay out.

## Programs

| Program | Way in | Tried with |
| --- | --- | --- |
| A Real Engine | Files in the project, see [a-real-engine.md](a-real-engine.md) | 0.6.0 |
| Blender | A folder of `.blend` files, one per asset, made for the asset browser | 5.1 |
| Unity | Files below `Assets`, and a script in the project that makes the materials | 6000.3, built-in and URP |
| Unreal Engine | Unreal makes `.uasset` files in an empty project, the app copies them | 5.7 |
| Cinema 4D, 3ds Max, SketchUp | Only "Open in" for one asset | Never, there was none to try |

### Blender

Connect any folder. Each model, material and sky becomes a `.blend` with its pictures packed, marked as an asset, with the
tags, the note and the picture from the app. Add the folder in Blender under Preferences, File Paths, Asset Libraries.
Single pictures go to `textures`, sounds to `sounds`.

### Unity

- FBX, OBJ and DAE are copied, everything else becomes FBX through Blender.
- The app cannot write materials that fit every pipeline. It writes `*.assetlibrary.json` files and puts
  `Assets/AssetLibrary/Editor/AssetLibraryImporter.cs` into the project, which the check announces. The script makes `.mat` files for the
  built-in pipeline, URP or HDRP as soon as Unity has the focus. It never touches a material again until its description
  changes, and may be deleted. The way it handles HDRP was not tried.
- One mask holds metal (red), occlusion (green) and smoothness (alpha), which all three pipelines read.
- Colors in the points of a model only show with the lit shaders for particles, so painted models get those. HDRP has none.
  Projects that count with linear colors get them as linear numbers.
- Only the version of the editor that the project was made with opens it. Another one would change it for good.

### Unreal Engine

- Only Unreal writes `.uasset` files. `unreal.py` runs in an empty project in a temporary folder and makes everything at the
  place where it will be, `/Game/AssetLibrary/<name>`. Then the files are copied, like "Migrate" does. The project itself is not
  opened, so it can be open in the editor.
- The project has to belong to an installed version, 5.4 or newer. Assets of a newer version do not open in an older one.
- The start of Unreal takes half a minute, whether for one asset or for a hundred.
- FBX, OBJ and glTF go in directly, everything else as GLB through Blender. All parts of a model become one mesh.
- Materials have a texture for color, normal, occlusion with roughness and metal, and emission, and parameters for the rest.
  Height maps are left out. HDR files become cube maps, EXR files only flat pictures.

### Cinema 4D, 3ds Max, SketchUp

Written after their documentation, and not tried, which the settings say too. Cinema 4D gets the file, 3ds Max a MAXScript
with `importFile`, SketchUp a Ruby script with `model.import`. What they cannot read becomes FBX or GLB through Blender.
`-RubyStartup` of SketchUp is only known from its forum.

## Known limits

- glTF factors for metal and roughness are ignored where a map says the same thing.
- Clear coat, transmission and other extensions of glTF do not reach Unity and Unreal.
- Files that an earlier import made and a later one no longer makes stay in the project.
