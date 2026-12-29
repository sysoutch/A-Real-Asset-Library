import { create } from "zustand";
import { api, type Collection } from "@/lib/api";

interface Collections {
  /** Projects and collections by name. `null` until they are known. */
  collections: Collection[] | null;
  /** Goes up when tags, notes or the like change, so that open details look again. */
  version: number;
  load: () => Promise<void>;
  bump: () => void;
}

export const useCollections = create<Collections>()((set) => ({
  collections: null,
  version: 0,
  load: async () => set({ collections: await api.collections() }),
  bump: () => set((now) => ({ version: now.version + 1 })),
}));

/** Those directly inside, projects first. */
export function childrenOf(all: Collection[], parent: number | null): Collection[] {
  const own = all.filter((one) => one.parentId === parent);
  return [...own.filter((one) => one.isProject), ...own.filter((one) => !one.isProject)];
}

/** The way to a collection from the top, itself at the end. */
export function wayTo(all: Collection[], id: number | null | undefined): Collection[] {
  const own = all.find((one) => one.id === id);
  return own ? [...wayTo(all, own.parentId), own] : [];
}

/** All in the order of the tree, with how deep they are. */
export function asTree(all: Collection[], parent: number | null = null, depth = 0): { collection: Collection; depth: number }[] {
  return childrenOf(all, parent).flatMap((collection) => [
    { collection, depth },
    ...asTree(all, collection.id, depth + 1),
  ]);
}
