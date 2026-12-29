import { create } from "zustand";
import { persist } from "zustand/middleware";

export type Theme = "dark" | "light" | "system";

export const TILE = { least: 96, most: 320, usual: 168 };
/** At its smallest, the name of the app still fits into one line above it. */
export const SIDEBAR = { least: 216, most: 400, usual: 244, rail: 52 };
export const INSPECTOR = { least: 260, most: 560, usual: 320 };
/** Below this width, both panels next to the assets would leave no room for them. */
export const NARROW = 1040;

interface Layout {
  theme: Theme;
  display: "grid" | "list";
  tile: number;
  sidebarWidth: number;
  inspectorWidth: number;
  /** What the user chose for wide windows. Narrow ones start with both closed. */
  sidebar: boolean;
  inspector: boolean;
  narrow: boolean;
  narrowSidebar: boolean;
  narrowInspector: boolean;
  set: (change: Partial<Layout>) => void;
  toggleSidebar: () => void;
  toggleInspector: () => void;
}

export const useLayout = create<Layout>()(
  persist(
    (set) => ({
      theme: "dark",
      display: "grid",
      tile: TILE.usual,
      sidebarWidth: SIDEBAR.usual,
      inspectorWidth: INSPECTOR.usual,
      sidebar: true,
      inspector: true,
      narrow: false,
      narrowSidebar: false,
      narrowInspector: false,
      set,
      toggleSidebar: () =>
        set((now) => (now.narrow ? { narrowSidebar: !now.narrowSidebar } : { sidebar: !now.sidebar })),
      toggleInspector: () =>
        set((now) => (now.narrow ? { narrowInspector: !now.narrowInspector } : { inspector: !now.inspector })),
    }),
    {
      name: "layout",
      partialize: ({ theme, display, tile, sidebarWidth, inspectorWidth, sidebar, inspector }) => ({
        theme, display, tile, sidebarWidth, inspectorWidth, sidebar, inspector,
      }),
    },
  ),
);

export const isSidebarOpen = (now: Layout) => (now.narrow ? now.narrowSidebar : now.sidebar);
export const isInspectorOpen = (now: Layout) => (now.narrow ? now.narrowInspector : now.inspector);
