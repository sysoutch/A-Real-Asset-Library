import { create } from "zustand";
import { api, type Connection, type Program } from "@/lib/api";

interface Connections {
  /** Projects of other programs, by name. */
  connections: Connection[];
  /** The programs that the app works with, whether they are there or not. */
  programs: Program[];
  /** Goes up when something was imported, so that open details look again. */
  version: number;
  load: () => Promise<void>;
  loadPrograms: () => Promise<void>;
  bump: () => void;
}

export const useConnections = create<Connections>()((set) => ({
  connections: [],
  programs: [],
  version: 0,
  load: async () => set({ connections: await api.connections() }),
  loadPrograms: async () => set({ programs: await api.programs() }),
  bump: () => set((now) => ({ version: now.version + 1 })),
}));
