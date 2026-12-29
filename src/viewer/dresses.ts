import { api, fileUrl, type Asset } from "@/lib/api";
import type { Dress } from "./open";

/** The materials that a Unity pack has for a model, with addresses for the viewer. */
export async function dressesOf(asset: Asset): Promise<Dress[]> {
  if (asset.format !== "fbx" && asset.format !== "obj") return [];
  const dresses = await api.modelDress(asset.id).catch(() => []);
  return dresses.map(({ textures, ...rest }) => ({
    ...rest,
    maps: textures.map(({ map, path, scale }) => ({ map, scale, url: fileUrl(asset.rootId, path) })),
  }));
}
