export interface Folder {
  name: string;
  path: string;
  /** Assets in it and in all folders inside of it. */
  count: number;
  children: Folder[];
}

/** Makes a tree from the folders that have assets directly in them. */
export function buildTree(folders: [path: string, count: number][]): Folder[] {
  const top: Folder[] = [];
  const known = new Map<string, Folder>();
  for (const [path, count] of folders) {
    let siblings = top;
    let place = "";
    for (const name of path.split("/").filter(Boolean)) {
      place = place ? `${place}/${name}` : name;
      let folder = known.get(place);
      if (!folder) {
        folder = { name, path: place, count: 0, children: [] };
        known.set(place, folder);
        siblings.push(folder);
      }
      folder.count += count;
      siblings = folder.children;
    }
  }
  return top;
}
