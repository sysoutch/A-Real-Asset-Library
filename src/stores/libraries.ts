import { create } from "zustand";
import { api, type Library, type Root, type ScanStatus } from "@/lib/api";

interface Libraries {
  /** `null` until they are known. */
  libraries: Library[] | null;
  scan: ScanStatus;
  /** Goes up when assets change, so that open lists know to look again. */
  version: number;
  load: () => Promise<Library[]>;
  setScan: (scan: ScanStatus) => void;
  bump: () => void;
}

export const useLibraries = create<Libraries>()((set) => ({
  libraries: null,
  scan: { current: null, waiting: [] },
  version: 0,
  load: async () => {
    const libraries = await api.libraries();
    set({ libraries });
    return libraries;
  },
  setScan: (scan) => set({ scan }),
  bump: () => set((now) => ({ version: now.version + 1 })),
}));

export function findRoot(libraries: Library[] | null, id: number | undefined): Root | undefined {
  return libraries?.flatMap((library) => library.roots).find((root) => root.id === id);
}
