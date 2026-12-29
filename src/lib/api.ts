/** Everything that the interface can ask the backend for. See src-tauri/src/commands.rs. */
import { Channel, convertFileSrc, invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";

export const KINDS = [
  "model", "material", "texture", "hdri", "decal", "scene", "animation", "audio", "reference",
] as const;
export type Kind = (typeof KINDS)[number];

export type SortBy = "name" | "added" | "modified" | "size" | "pixels" | "kind" | "triangles" | "copies";

export type MapKind =
  | "baseColor" | "normal" | "normalGl" | "normalDx" | "roughness" | "glossiness" | "metallic" | "specular"
  | "occlusion" | "height" | "emission" | "opacity" | "orm" | "rma" | "mra" | "srm" | "metallicRoughness"
  | "maskMap" | "metallicSmoothness" | "specularSmoothness";

export interface Filter {
  libraryId?: number;
  rootId?: number;
  folder?: string;
  kind?: Kind;
  formats?: string[];
  text?: string;
  minPixels?: number;
  addedAfter?: number;
  broken?: boolean;
  copies?: boolean;
  triangles?: [number, number];
  animated?: boolean;
  rigged?: boolean;
  maps?: MapKind[];
  minSize?: number;
  powerOfTwo?: boolean;
  /** With all collections inside of it. */
  collectionId?: number;
  favorites?: boolean;
  tags?: number[];
  untagged?: boolean;
  noted?: boolean;
}

export interface TagCount {
  id: number;
  name: string;
  count: number;
}

/** What the user added to some assets. */
export interface Marks {
  favorites: number;
  tags: TagCount[];
  /** Id, and how many of the assets are in it. */
  collections: [number, number][];
  /** Only for one asset alone. */
  note: string;
}

export interface Collection {
  id: number;
  parentId: number | null;
  name: string;
  isProject: boolean;
  note: string;
  assets: number;
}

export interface Exported {
  folder: string;
  files: number;
  bytes: number;
  missing: string[];
}

export interface Root {
  id: number;
  libraryId: number;
  path: string;
  state: "new" | "ready" | "offline";
  scannedAt: number | null;
  assets: number;
  missing: number;
  problems: number;
}

export interface Library {
  id: number;
  name: string;
  roots: Root[];
  kinds: Partial<Record<Kind, number>>;
}

export interface Asset {
  id: number;
  name: string;
  kind: Kind;
  foundKind: Kind | null;
  format: string;
  formatLabel: string;
  /** Where the main file is, below its root. */
  path: string;
  folder: string;
  rootId: number;
  size: number;
  fileCount: number;
  width: number | null;
  height: number | null;
  modified: number;
  addedAt: number;
  missing: boolean;
  lostRefs: number;
  /** The main file is empty, unreadable or not what its name says. */
  faulty: boolean;
  /** How many textures a material is made of. 0 for everything else. */
  maps: number;
  triangles: number | null;
  /** A picture can be made of it. */
  picture: boolean;
  /** The viewer can open it, and makes its picture too. */
  solid: boolean;
  favorite: boolean;
  /** The user wants to see it from its other side. */
  turned: boolean;
}

export interface AssetFile {
  path: string;
  role: "main" | "texture" | "buffer" | "material" | "part";
  formatLabel: string;
  size: number;
  width: number | null;
  height: number | null;
  content: "ok" | "unchecked" | "mismatch" | "empty" | "unreadable" | "cloud";
  missing: boolean;
}

export interface Details extends Asset {
  library: string;
  root: string;
  fullPath: string;
  files: AssetFile[];
  lost: string[];
  model: ModelFacts | null;
  textures: TextureMap[];
  /** Other assets whose main file is the same. */
  copies: { id: number; name: string; fullPath: string }[];
}

export interface TextureMap {
  fileId: number;
  path: string;
  map: MapKind;
  byHand: boolean;
  modified: number;
  width: number | null;
  height: number | null;
  size: number;
  missing: boolean;
}

/** `null` is "the file does not say". */
export interface ModelFacts {
  triangles: number | null;
  vertices: number | null;
  meshes: number | null;
  materials: number | null;
  textures: number | null;
  animations: number | null;
  bones: number | null;
  morphs: number | null;
  size: [number, number, number] | null;
  inMeters: boolean;
  madeWith: string | null;
  extensions: string[];
  required: string[];
  picture: boolean;
}

/** A material that a Unity pack gives to a model. */
export interface PackMaterial {
  name: string;
  textures: { map: MapKind; path: string; scale: [number, number] }[];
  color: [number, number, number, number] | null;
  metallic: number | null;
  smoothness: number | null;
  cutoff: number | null;
  transparent: boolean;
}

/** What the viewer finds out about a model. */
export interface Measured {
  triangles: number;
  vertices: number;
  meshes: number;
  materials: number;
  animations: number;
  bones: number;
  size: [number, number, number] | null;
  inMeters: boolean;
}

export interface Counts {
  kinds: Partial<Record<Kind, number>>;
  formats: { id: string; label: string; count: number }[];
  tags: TagCount[];
}

export interface Problem {
  path: string;
  message: string;
}

export interface ScanStatus {
  current: {
    rootId: number;
    path: string;
    progress: { stage: "looking" | "reading" | "sorting" | "comparing"; done: number; total: number };
  } | null;
  waiting: number[];
}

export interface ScanFinished {
  rootId: number;
  path: string;
  summary: {
    outcome: "finished" | "stopped" | "offline";
    added: number;
    changed: number;
    missing: number;
    unchanged: number;
    problems: number;
  } | null;
  error: string | null;
  asked: boolean;
}

export interface Storage {
  folder: string;
  database: number;
  pictures: number;
}

/** A program that assets can be imported into. */
export interface Program {
  id: ProgramId;
  name: string;
  /** The newest version that the app was tried with. Empty if nobody could try it yet. */
  tested: string;
  /** What a project of it is. `null` if the app only opens files in it. */
  project: string | null;
  /** The formats of files that it can open. */
  shows: string[];
  installations: Installation[];
  /** The one that the app starts. */
  chosen: Installation | null;
  byHand: boolean;
}

export interface Installation {
  path: string;
  version: string;
  /** Newer than what the app was tried with. */
  untested: boolean;
}

export type ProgramId = "aRealEngine" | "blender" | "unity" | "unreal" | "cinema4d" | "max" | "sketchup";

/** A project of a program that belongs to a project in the app. */
export interface Connection {
  id: number;
  collectionId: number;
  program: ProgramId;
  programName: string;
  /** What is left to do there after an import. */
  after: string | null;
  path: string;
  name: string;
  options: ImportOptions;
  there: boolean;
}

export interface RecentProject {
  path: string;
  name: string;
  connected: boolean;
}

export interface ImportOptions {
  folder: string;
  largest: number | null;
  normals: "detect" | "up" | "down";
  transparency: "holes" | "glass";
  depth: number;
  existing: "skip" | "replace" | "copy";
}

export type ImportStatus = "upToDate" | "outdated" | "changedThere" | "bothChanged" | "removed";

export interface Import {
  id: number;
  connectionId: number;
  assetId: number;
  importedAt: number;
  status: ImportStatus;
  /** What each file is for, and where it is in the project. */
  targets: [string, string][];
}

export interface CheckedImport {
  id: number;
  name: string;
  kind: Kind;
  status: ImportStatus | null;
  action: "add" | "update" | "replace" | "copy" | "skip" | "impossible";
  findings: { level: "info" | "loss" | "blocker"; text: string }[];
  files: { path: string; how: string; replaces: boolean }[];
  /** The settings that matter for it. */
  uses: (keyof ImportOptions)[];
}

export interface ImportReport {
  imported: number;
  updated: number;
  skipped: number;
  files: number;
  failed: [string, string][];
  stopped: boolean;
}

export interface ImportEvent {
  id: number;
  assetName: string;
  what: "imported" | "updated" | "failed";
  detail: string;
  at: number;
}

export const api = {
  libraries: () => invoke<Library[]>("libraries"),
  createLibrary: (name: string) => invoke<number>("create_library", { name }),
  renameLibrary: (id: number, name: string) => invoke<void>("rename_library", { id, name }),
  removeLibrary: (id: number) => invoke<void>("remove_library", { id }),
  addFolder: (libraryId: number, path: string) => invoke<number>("add_folder", { libraryId, path }),
  removeFolder: (id: number) => invoke<void>("remove_folder", { id }),
  moveFolder: (id: number, libraryId: number) => invoke<void>("move_folder", { id, libraryId }),
  relocateFolder: (id: number, path: string) => invoke<void>("relocate_folder", { id, path }),
  forgetMissing: (id: number) => invoke<number>("forget_missing", { id }),
  scanProblems: (id: number) => invoke<Problem[]>("scan_problems", { id }),
  subfolders: (id: number) => invoke<[string, number][]>("subfolders", { id }),
  assetIds: (filter: Filter, sort: SortBy, descending: boolean) =>
    invoke<number[]>("asset_ids", { filter, sort, descending }),
  assets: (ids: number[]) => invoke<Asset[]>("assets", { ids }),
  assetCounts: (filter: Filter) => invoke<Counts>("asset_counts", { filter }),
  assetTotal: (filter: Filter) => invoke<number>("asset_total", { filter }),
  assetDetails: (id: number) => invoke<Details>("asset_details", { id }),
  assetPaths: (ids: number[]) => invoke<string[]>("asset_paths", { ids }),
  chooseKind: (ids: number[], kind: Kind | null) => invoke<void>("choose_kind", { ids, kind }),
  setMap: (assetId: number, fileId: number, map: MapKind | null) => invoke<void>("set_map", { assetId, fileId, map }),
  combineTextures: (ids: number[], name: string) => invoke<number>("combine_textures", { ids, name }),
  splitMaterials: (ids: number[]) => invoke<void>("split_materials", { ids }),
  forgetMapChoices: (ids: number[]) => invoke<void>("forget_map_choices", { ids }),
  /** How many files too many there are among these, and their bytes. */
  spareCopies: (ids: number[]) => invoke<[number, number]>("spare_copies", { ids }),
  modelDress: (id: number) => invoke<PackMaterial[]>("model_dress", { id }),
  modelPicture: (id: number) => invoke<"notYet" | "there" | "failed">("model_picture", { id }),
  /** No bytes are "it did not work", so that nobody tries again. */
  keepModelPicture: (asset: Pick<Asset, "id" | "modified" | "turned">, picture: ArrayBuffer, measured: Measured | null, reason?: string) =>
    invoke<void>("keep_model_picture", new Uint8Array(picture), {
      headers: {
        asset: String(asset.id),
        modified: String(asset.modified),
        turned: String(asset.turned),
        ...(measured ? { measured: JSON.stringify(measured) } : {}),
        // Headers only take plain letters.
        ...(reason ? { reason: encodeURIComponent(reason) } : {}),
      },
    }),
  marks: (ids: number[]) => invoke<Marks>("marks", { ids }),
  setFavorite: (ids: number[], on: boolean) => invoke<void>("set_favorite", { ids, on }),
  setTurned: (id: number, on: boolean) => invoke<void>("set_turned", { id, on }),
  setNote: (id: number, text: string) => invoke<void>("set_note", { id, text }),
  tags: () => invoke<TagCount[]>("tags"),
  /** Several names are separated by commas. */
  addTags: (ids: number[], names: string) => invoke<void>("add_tags", { ids, names }),
  removeTag: (ids: number[], tag: number) => invoke<void>("remove_tag", { ids, tag }),
  renameTag: (id: number, name: string) => invoke<void>("rename_tag", { id, name }),
  deleteTag: (id: number) => invoke<void>("delete_tag", { id }),
  collections: () => invoke<Collection[]>("collections"),
  createCollection: (name: string, parent: number | null, project: boolean) =>
    invoke<number>("create_collection", { name, parent, project }),
  renameCollection: (id: number, name: string) => invoke<void>("rename_collection", { id, name }),
  setCollectionNote: (id: number, text: string) => invoke<void>("set_collection_note", { id, text }),
  moveCollection: (id: number, parent: number | null) => invoke<void>("move_collection", { id, parent }),
  removeCollection: (id: number) => invoke<void>("remove_collection", { id }),
  /** Says how many were new to it. */
  addToCollection: (id: number, assets: number[]) => invoke<number>("add_to_collection", { id, assets }),
  /** `inside` also takes them out of the collections inside of it. */
  takeOutOfCollection: (id: number, assets: number[], inside: boolean) =>
    invoke<void>("take_out_of_collection", { id, assets, inside }),
  exportSize: (ids: number[]) => invoke<{ files: number; bytes: number; missing: number }>("export_size", { ids }),
  /** `null` if it was stopped. */
  exportAssets: (ids: number[], target: string, name: string, then: (done: number, total: number) => void) => {
    const onProgress = new Channel<[number, number]>();
    onProgress.onmessage = ([done, total]) => then(done, total);
    return invoke<Exported | null>("export_assets", { ids, target, name, onProgress });
  },
  stopExport: () => invoke<void>("stop_export"),
  showPath: (path: string) => invoke<void>("show_path", { path }),
  startScan: (ids: number[], everything: boolean) => invoke<void>("start_scan", { ids, everything }),
  stopScans: () => invoke<void>("stop_scans"),
  scanStatus: () => invoke<ScanStatus>("scan_status"),
  showInFolder: (id: number) => invoke<void>("show_in_folder", { id }),
  openFile: (id: number) => invoke<void>("open_file", { id }),
  showFolder: (id: number) => invoke<void>("show_folder", { id }),
  storage: () => invoke<Storage>("storage"),
  clearPictures: () => invoke<void>("clear_pictures"),
  watching: () => invoke<boolean>("watching"),
  setWatching: (on: boolean) => invoke<void>("set_watching", { on }),
  windowReady: () => invoke<void>("window_ready"),
  programs: () => invoke<Program[]>("programs"),
  chooseProgram: (program: ProgramId, path: string | null) => invoke<void>("choose_program", { program, path }),
  recentProjects: (program: ProgramId) => invoke<RecentProject[]>("recent_projects", { program }),
  connections: () => invoke<Connection[]>("connections"),
  /** Without a collection, it makes a project with the same name. */
  connectProject: (program: ProgramId, path: string, collection: number | null) =>
    invoke<Connection>("connect_project", { program, path, collection }),
  disconnectProject: (id: number) => invoke<void>("disconnect_project", { id }),
  openProject: (id: number) => invoke<void>("open_project", { id }),
  showInProgram: (program: ProgramId, id: number) => invoke<void>("show_in_program", { program, id }),
  imports: (connection: number) => invoke<Import[]>("imports", { connection }),
  importsOfAsset: (id: number) => invoke<Import[]>("imports_of_asset", { id }),
  importHistory: (connection: number) => invoke<ImportEvent[]>("import_history", { connection }),
  checkImport: (connection: number, ids: number[], options: ImportOptions) =>
    invoke<CheckedImport[]>("check_import", { connection, ids, options }),
  importAssets: (connection: number, ids: number[], options: ImportOptions, then: (done: number, total: number, name: string) => void) => {
    const onProgress = new Channel<[number, number, string]>();
    onProgress.onmessage = ([done, total, name]) => then(done, total, name);
    return invoke<ImportReport>("import_assets", { connection, ids, options, onProgress });
  },
  stopImport: () => invoke<void>("stop_import"),
};

export const events = {
  /** `true` if assets changed, `false` if only the time of the last scan did. */
  librariesChanged: (then: (assets: boolean) => void) =>
    listen<boolean>("libraries-changed", (event) => then(event.payload)),
  scanStatus: (then: (status: ScanStatus) => void) =>
    listen<ScanStatus>("scan-status", (event) => then(event.payload)),
  scanFinished: (then: (scan: ScanFinished) => void) =>
    listen<ScanFinished>("scan-finished", (event) => then(event.payload)),
};

/** Goes up with `DRAWN` in `thumbs.rs`, or else the window keeps showing the old pictures of models. */
const DRAWN = 2;

/** The address of a picture of an asset. A changed file has another one, and so has the other side of a model. */
export function pictureOf(asset: Pick<Asset, "id" | "modified" | "turned">, side: 320 | 1280): string {
  return `${convertFileSrc(String(asset.id), "thumb")}?side=${side}&v=${asset.modified}-${DRAWN}${asset.turned ? "-turned" : ""}`;
}

/** The same for one texture of a material. */
export function pictureOfFile(file: Pick<TextureMap, "fileId" | "modified">, side: 320 | 1280 | 2048): string {
  return `${convertFileSrc(`file-${file.fileId}`, "thumb")}?side=${side}&v=${file.modified}`;
}

/** The address of the main file of an asset. Files next to it can be reached from there. */
export function modelUrl(asset: Pick<Asset, "rootId" | "path">): string {
  return fileUrl(asset.rootId, asset.path);
}

export function fileUrl(rootId: number, path: string): string {
  // `convertFileSrc` would hide the slashes, and the way to the neighbors with them.
  return convertFileSrc("", "model") + [rootId, ...path.split("/").map(encodeURIComponent)].join("/");
}

/** An asset as light for the viewer. */
export function lightUrl(asset: Pick<Asset, "id" | "modified">): string {
  return `${convertFileSrc(`light-${asset.id}`, "thumb")}?v=${asset.modified}`;
}

/** Errors of the backend are objects with a sentence for people in them. */
export function messageOf(error: unknown): string {
  if (typeof error === "string") return error;
  if (error && typeof error === "object" && "message" in error) return String(error.message);
  return "Something went wrong.";
}
