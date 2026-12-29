/** What menus, keys and buttons do. Each tells the user if it did not work. */
import { open } from "@tauri-apps/plugin-dialog";
import { toast } from "sonner";
import { useBrowse, useRows } from "@/stores/browse";
import { useCollections } from "@/stores/collections";
import { useConnections } from "@/stores/connections";
import { useDialogs } from "@/stores/dialogs";
import { useLibraries } from "@/stores/libraries";
import { tryPicturesAgain } from "@/components/picture";
import { api, messageOf, type Asset, type Collection, type Connection, type Kind, type ScanFinished } from "./api";
import { countOf, formatCount, lastPart } from "./format";
import { KIND_INFO } from "./kinds";

/** Runs something and shows what went wrong. Says whether it worked. */
export async function attempt(work: () => Promise<unknown>): Promise<boolean> {
  try {
    await work();
    return true;
  } catch (error) {
    toast.error(messageOf(error));
    return false;
  }
}

/** Lists, counts and rows, after something about the assets changed. */
export async function renewAll() {
  tryPicturesAgain();
  useRows.getState().renew();
  useLibraries.getState().bump();
  await Promise.all([useLibraries.getState().load(), useCollections.getState().load(), useBrowse.getState().refresh()]);
}

/** After the user added something to assets: what they are did not change. */
export async function renewMarks() {
  useRows.getState().renew();
  useCollections.getState().bump();
  await Promise.all([useCollections.getState().load(), useBrowse.getState().refresh()]);
}

export async function setFavorite(ids: number[], on: boolean) {
  if (ids.length > 0 && (await attempt(() => api.setFavorite(ids, on)))) await renewMarks();
}

/** Shows a model from its other side, also in lists and after a restart. */
export async function setTurned(id: number, on: boolean) {
  if (await attempt(() => api.setTurned(id, on))) await renewMarks();
}

/** On if any of them is not one yet, as people expect of a switch for many. */
export function toggleFavorites(ids: number[]) {
  const { rows } = useRows.getState();
  void setFavorite(ids, ids.some((id) => !rows.get(id)?.favorite));
}

export async function addToCollection(collection: Pick<Collection, "id" | "name">, ids: number[]) {
  await attempt(async () => {
    const added = await api.addToCollection(collection.id, ids);
    await renewMarks();
    if (added === 0) toast(`Already in ${collection.name}`);
    else toast.success(`${countOf(added, "asset")} added to ${collection.name}`);
  });
}

export async function takeOut(collection: Collection, ids: number[], inside: boolean) {
  if (!(await attempt(() => api.takeOutOfCollection(collection.id, ids, inside)))) return;
  await renewMarks();
  toast.success(`${countOf(ids.length, "asset")} removed from ${collection.name}`);
}

export async function exportCollection(collection: Collection) {
  await attempt(async () => {
    const ids = await api.assetIds({ collectionId: collection.id }, "name", false);
    useDialogs.getState().open({ name: "export", ids, first: collection.name });
  });
}

/** Shows what importing assets, or all of its project, would do. */
export async function importInto(connection: Connection, ids?: number[]) {
  await attempt(async () => {
    const all = ids ?? (await api.assetIds({ collectionId: connection.collectionId }, "name", false));
    useDialogs.getState().open({ name: "import", connection, ids: all });
  });
}

/** After a project was connected, disconnected or imported into. */
export async function renewConnections() {
  useConnections.getState().bump();
  await Promise.all([useConnections.getState().load(), renewMarks()]);
}

/** Everything with a tag, wherever it is. */
export function showTag(id: number) {
  const { show, enter, filter, clearFilters } = useBrowse.getState();
  clearFilters();
  show("all");
  enter({});
  filter({ tags: [id] });
}

export async function pickFolders(title: string): Promise<string[]> {
  const picked = await open({ directory: true, multiple: true, title });
  return picked ?? [];
}

export async function addFolders(libraryId: number, folders: string[]) {
  let added = 0;
  for (const folder of folders) {
    if (await attempt(() => api.addFolder(libraryId, folder))) added += 1;
  }
  if (added > 0) await useLibraries.getState().load();
  return added;
}

export async function chooseAndAdd(libraryId: number) {
  await attempt(async () => addFolders(libraryId, await pickFolders("Choose folders with assets")));
}

/** Makes a library from folders, with the name of the first one. */
export async function libraryFromFolders(folders: string[]) {
  if (folders.length === 0) return;
  const names = new Set(useLibraries.getState().libraries?.map((library) => library.name.toLowerCase()));
  const base = lastPart(folders[0]).replace(/:$/, "") || "Library";
  let name = base;
  for (let number = 2; names.has(name.toLowerCase()); number += 1) name = `${base} ${number}`;
  await attempt(async () => {
    const id = await api.createLibrary(name.slice(0, 80));
    const added = await addFolders(id, folders);
    // A library without anything in it was not what the user wanted.
    if (added === 0) await api.removeLibrary(id);
    await useLibraries.getState().load();
    if (added > 0) useBrowse.getState().enter({ libraryId: id });
  });
}

export async function relocate(rootId: number) {
  await attempt(async () => {
    const path = await open({ directory: true, title: "Where is this folder now?" });
    if (!path) return;
    await api.relocateFolder(rootId, path);
    await renewAll();
  });
}

export async function moveFolder(rootId: number, libraryId: number, name: string) {
  const moved = await attempt(() => api.moveFolder(rootId, libraryId));
  if (!moved) return;
  toast.success(`Moved to ${name}. The files stay where they are.`);
  const { scope, enter } = useBrowse.getState();
  if (scope.rootId === rootId) enter({ libraryId, rootId, folder: scope.folder });
  await renewAll();
}

export function scanEverything(everything = false) {
  const roots = useLibraries.getState().libraries?.flatMap((library) => library.roots) ?? [];
  if (roots.length > 0) void attempt(() => api.startScan(roots.map((root) => root.id), everything));
}

export async function copyPaths(ids: number[]) {
  await attempt(async () => {
    await navigator.clipboard.writeText((await api.assetPaths(ids)).join("\n"));
    toast.success(ids.length === 1 ? "Path copied" : `${countOf(ids.length, "path")} copied`);
  });
}

export async function chooseKind(ids: number[], kind: Kind | null) {
  if (!(await attempt(() => api.chooseKind(ids, kind)))) return;
  const what = countOf(ids.length, "asset");
  toast.success(
    kind ? `${what} set to ${KIND_INFO[kind].one}` : `${what} back to the category that was found`,
  );
  await renewAll();
}

export async function splitMaterials(ids: number[]) {
  if (!(await attempt(() => api.splitMaterials(ids)))) return;
  toast.success("The textures stand for themselves again");
  await renewAll();
}

export async function forgetMapChoices(ids: number[]) {
  if (await attempt(() => api.forgetMapChoices(ids))) await renewAll();
}

/** Pictures open large in the app, the rest in the program that Windows has for it. */
export function openAsset(asset: Asset) {
  if (asset.picture && !asset.missing) useDialogs.getState().open({ name: "look", id: asset.id });
  else void attempt(() => api.openFile(asset.id));
}

/** Scans that ended since the last message, so that ten folders do not make ten messages. */
let ended: ScanFinished[] = [];
let telling: number | undefined;
/** Long enough for the next folder in line to start. */
const TOGETHER = 300;

export function tellAboutScan(scan: ScanFinished) {
  if (scan.error) {
    toast.error(`Could not scan ${lastPart(scan.path)}. ${scan.error}`);
  } else if (scan.summary && scan.asked) {
    ended.push(scan);
    clearTimeout(telling);
    telling = window.setTimeout(tellTogether, TOGETHER);
  }
}

function tellTogether() {
  if (useLibraries.getState().scan.current) {
    telling = window.setTimeout(tellTogether, TOGETHER);
    return;
  }
  const offline = ended.filter((scan) => scan.summary?.outcome === "offline");
  const scans = ended.filter((scan) => !offline.includes(scan));
  ended = [];
  if (offline.length > 0) {
    const names = offline.map((scan) => lastPart(scan.path)).join(", ");
    toast.warning(`${names} cannot be reached. What the app knows about it stays.`);
  }
  if (scans.length === 0) return;
  const name = scans.length === 1 ? lastPart(scans[0].path) : countOf(scans.length, "folder");
  const sum = (part: "added" | "changed" | "missing") =>
    scans.reduce((all, scan) => all + (scan.summary?.[part] ?? 0), 0);
  if (scans.some((scan) => scan.summary?.outcome === "stopped")) {
    toast(`Stopped. ${countOf(sum("added"), "new file")} from ${name} are kept.`);
    return;
  }
  const news = [
    sum("added") > 0 && countOf(sum("added"), "new file"),
    sum("changed") > 0 && `${formatCount(sum("changed"))} changed`,
    sum("missing") > 0 && `${formatCount(sum("missing"))} missing`,
  ].filter(Boolean);
  // One message is enough when the only news is the bad one.
  if (news.length === 0 && offline.length > 0) return;
  toast.success(news.length > 0 ? `${name}: ${news.join(", ")}` : `${name}: nothing changed`);
}
