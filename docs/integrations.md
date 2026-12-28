# Integrations

Design for phases 5 and 6. Nothing of this is built yet. What A Real Engine really offers is in
[a-real-engine.md](a-real-engine.md).

## One module per program

Each program gets a module in `crates/quarry_integrations` that implements one trait. The core and the interface only know the
trait. A new program means a new module and one line in the registry.

```rust
pub trait Integration: Send + Sync {
    fn about(&self) -> About;                       // id, name, version tested with
    fn installations(&self) -> Vec<Installation>;   // may be empty, never an error
    fn recent_projects(&self) -> Vec<PathBuf>;
    fn open_project(&self, folder: &Path) -> Result<Project>;   // checks that it is one
    fn formats(&self) -> &[FormatRule];             // as it is, convert, or not at all
    fn check(&self, asset: &AssetFiles, project: &Project) -> Vec<Finding>;
    fn plan(&self, asset: &AssetFiles, project: &Project, options: &Options) -> Result<Plan>;
    fn tell_editor(&self, project: &Project) -> Result<Told>;   // optional, after the files are there
}
```

`plan` only decides. It returns a list of steps that can be shown, and one common runner carries them out:

```rust
pub enum Step {
    Copy     { from: FileId, to: ProjectPath },
    Convert  { from: FileId, to: ProjectPath, how: Conversion },
    Pack     { channels: [Channel; 3], to: ProjectPath },   // occlusion, roughness, metallic
    PackGltf { from: FileId, to: ProjectPath },
    Write    { text: String, to: ProjectPath },             // such as a .material.ron
}
```

That gives every program the preview, the undo of a failed import, the check for existing files and the history for free.

## An import

1. **Check**: findings with a level. *Info* (will be packed), *loss* (specular is dropped), *blocker* (Draco).
2. **Plan**: the steps, the target names, and which files exist already.
3. **Show**: the user sees findings, files and settings, and confirms.
4. **Run**: everything is written to temporary names in the target folder first, then renamed. If a step fails, the
   temporary files are removed and the project is as before.
5. **Remember**: source hash, written hash, path and options go into `project_assets` and `import_history`.
6. **Tell** the editor, if it is open and can be told.

Replacing a file needs a yes each time. If the project's file is not the one that Quarry wrote, the question says so.

### Status of an imported asset

| Source since import | File in project | Status |
| --- | --- | --- |
| Same | Same | Up to date |
| Changed | Same | Update available |
| Same | Changed | Changed in project |
| Changed | Changed | Both changed, ask what to keep |
| Any | Gone | Removed from project |

## Programs, in order

| Program | Way in | Known limits |
| --- | --- | --- |
| **A Real Engine** | Files in the project, optional MCP | See its own page |
| **Blender** | `blender --background --python`, and a small add-on for a running one | Has to be installed. Also converts BLEND, FBX and USD to glTF for the others |
| Unity | Files below `Assets`. Unity makes the `.meta` files itself | Materials depend on the render pipeline |
| Unreal | Python in the editor (`AssetImportTask`) | `.uasset` files cannot be written from outside |
| Cinema 4D, 3ds Max, SketchUp | A script inside each program | To be researched before work starts |
