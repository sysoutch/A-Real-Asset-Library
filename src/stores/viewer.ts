import { create } from "zustand";
import { persist } from "zustand/middleware";
import type { Look, Shape } from "@/viewer/stage";

interface Viewer extends Look {
  /** An HDRI of the library that lights everything, or the studio. */
  light: number | null;
  shape: Shape;
  repeats: number;
  /** Shows an HDRI behind the things that it lights, when it is what one looks at. */
  sky: boolean;
  /** Shows the picture of a material or an HDRI, not what it looks like in use. */
  flat: boolean;
  set: (change: Partial<Viewer>) => void;
}

/** How the viewer was left, so that the next model is seen in the same way. */
export const useViewer = create<Viewer>()(
  persist(
    (set) => ({
      shade: "material",
      wire: false,
      grid: true,
      bones: false,
      brightness: 1,
      turn: 0,
      surroundings: false,
      light: null,
      shape: "sphere",
      repeats: 1,
      sky: true,
      flat: false,
      set,
    }),
    { name: "viewer", partialize: ({ set: _, ...rest }) => rest },
  ),
);
