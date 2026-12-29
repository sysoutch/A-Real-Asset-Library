import { create } from "zustand";
import { api, type Connection } from "@/lib/api";

interface Connections {
  /** Projects of other programs, by name. */
  connections: Connection[];
  /** Goes up when something was imported, so that open details look again. */
  version: number;
  load: () => Promise<void>;
  bump: () => void;
}

export const useConnections = create<Connections>()((set) => ({
  connections: [],
  version: 0,
  load: async () => set({ connections: await api.connections() }),
  bump: () => set((now) => ({ version: now.version + 1 })),
}));
