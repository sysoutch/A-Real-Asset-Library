import { create } from "zustand";
import type { Collection, Connection, Library, Root } from "@/lib/api";

export type Dialog =
  | { name: "newLibrary"; folders?: string[] }
  | { name: "renameLibrary"; library: Library }
  | { name: "removeLibrary"; library: Library }
  | { name: "removeFolder"; root: Root }
  | { name: "forgetMissing"; root: Root }
  | { name: "problems"; root: Root }
  | { name: "settings" }
  /** `assets` go into it once it is there. */
  | { name: "newCollection"; project: boolean; parent?: Collection; assets?: number[] }
  | { name: "renameCollection"; collection: Collection }
  | { name: "removeCollection"; collection: Collection }
  | { name: "tags"; ids: number[] }
  | { name: "manageTags" }
  | { name: "export"; ids: number[]; first: string }
  /** Without a collection, connecting makes a new project. `ids` are imported right after. */
  | { name: "connect"; collection?: Collection; ids?: number[] }
  | { name: "disconnect"; connection: Connection }
  | { name: "import"; connection: Connection; ids: number[] }
  | { name: "history"; connection: Connection }
  | { name: "look"; id: number }
  | { name: "combine"; ids: number[]; first: string };

interface Dialogs {
  dialog: Dialog | null;
  open: (dialog: Dialog) => void;
  close: () => void;
}

export const useDialogs = create<Dialogs>()((set) => ({
  dialog: null,
  open: (dialog) => set({ dialog }),
  close: () => set({ dialog: null }),
}));
