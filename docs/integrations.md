# Integrations

How assets get into other programs. What A Real Engine offers is in [a-real-engine.md](a-real-engine.md).

## One module per program

Each program is a module in `crates/quarry_integrations` that implements one trait. The core and the interface only know
the trait. A new program is a new module, one line in `all()`, and its sign in `src/features/programs/marks.tsx`.

```rust
pub trait Program {
    fn about(&self) -> &'static About;                  // id, name, newest version it was tried with
    fn installations(&self) -> Vec<Installation>;       // may be empty, never an error
    fn recent(&self) -> Vec<PathBuf>;                   // projects that the program itself remembers
    fn project(&self, path: &Path) -> Result<Found>;    // checks that it is one
    fn plan(&self, item: &Item, options: &Options, names: &mut Names) -> Result<Plan>;
    fn open(&self, program: &Path, project: &Path) -> Command;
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
| `installed.rs` | Finding programs, and their versions from their properties |
| `store.rs` | Connections, imports, statuses, history |
| `import.rs` | All of it in order |

## An import

1. **Connect** a project of a program with a project in Quarry. Nothing is written into it.
2. **Check**: each asset gets a plan. Findings have a level: *info* (is packed), *loss* (specular is dropped), *blocker*
   (needs Draco).
3. **Show** findings, files and settings. The user confirms. The button says how many files are replaced.
4. **Write**: everything goes to temporary names in the target folder first, then takes its places. If something fails or is
   stopped, the project is as before. Three files are made at a time.
5. **Remember** size, time and hash of what was read and written, and add the asset to the project in Quarry.

One asset that fails does not stop the others.

### Status of an imported asset

| In the library | In the project | Status | Import again |
| --- | --- | --- | --- |
| Same | Same | Up to date | Left alone |
| Changed | Same | Newer in the library | Updated |
| Same | Changed | Changed in the project | Left alone |
| Changed | Changed | Changed on both sides | Left alone |
| Any | Gone | Removed from the project | Imported |

"Replace" and "Copy" are choices for one import at a time, and are never remembered. A file that Quarry did not write is
never replaced: a new one gets a number (`brick 2.png`).

### Normal maps

If neither the name nor the user says which way green points, `pictures::green` finds out from the pixels. The slopes of a
real surface fit together (the change of x along y is the change of y along x), and with green upside down they fit with
the opposite sign. It looks at single pixels and at blocks of four, and says nothing if they disagree or if the map is
flat. Then it is taken as OpenGL, with a note.

## Programs, in order

| Program | Way in | State |
| --- | --- | --- |
| A Real Engine | Files in the project | Done |
| Blender | `blender --background --python`. Also converts FBX, OBJ, USD and BLEND for the others | Next |
| Unity | Files below `Assets` | Designed |
| Unreal | Python in the editor (`AssetImportTask`), because `.uasset` files cannot be written from outside | Designed |
| Cinema 4D, 3ds Max, SketchUp | A script inside each program | To be researched |
