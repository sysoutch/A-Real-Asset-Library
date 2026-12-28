import { create } from "zustand";
import type { Library, Root } from "@/lib/api";

export type Dialog =
  | { name: "newLibrary"; folders?: string[] }
  | { name: "renameLibrary"; library: Library }
  | { name: "removeLibrary"; library: Library }
  | { name: "removeFolder"; root: Root }
  | { name: "forgetMissing"; root: Root }
  | { name: "problems"; root: Root }
  | { name: "settings" }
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
