import { getCurrentWindow } from "@tauri-apps/api/window";
import { useEffect } from "react";
import { Toaster } from "sonner";
import { TooltipProvider } from "@/components/ui/tooltip";
import { Browser } from "@/features/browser/browser";
import { Dialogs } from "@/features/dialogs/dialogs";
import { Inspector } from "@/features/inspector/inspector";
import { DragGhost } from "@/features/browser/drag";
import { DropArea } from "@/features/shell/drop-area";
import { TitleBar } from "@/features/shell/title-bar";
import { Sidebar } from "@/features/sidebar/sidebar";
import { renewAll, scanEverything, tellAboutScan } from "@/lib/actions";
import { api, events } from "@/lib/api";
import { useBrowse } from "@/stores/browse";
import { useCollections } from "@/stores/collections";
import { useConnections } from "@/stores/connections";
import { useDialogs } from "@/stores/dialogs";
import { NARROW, useLayout } from "@/stores/layout";
import { useLibraries } from "@/stores/libraries";

/** The window opens with everything in it, or after this time without. */
const PATIENCE = 1000;

function useBackend() {
  useEffect(() => {
    const { load, setScan } = useLibraries.getState();
    const stops = [
      events.scanStatus(setScan),
      events.scanFinished(tellAboutScan),
      events.librariesChanged((assets) => void (assets ? renewAll() : load()).catch(() => {})),
    ];
    // Listening first, so that nothing is missed in between.
    const filled = Promise.all(stops)
      .then(() => Promise.all([load(), useCollections.getState().load(), useConnections.getState().load(), useConnections.getState().loadPrograms(), useBrowse.getState().refresh(), api.scanStatus().then(setScan)]))
      .catch(() => {});
    void Promise.race([filled, new Promise((done) => setTimeout(done, PATIENCE))]).then(() => api.windowReady());
    return () => stops.forEach((stop) => void stop.then((end) => end()));
  }, []);
}

function useTheme() {
  const theme = useLayout((now) => now.theme);
  useEffect(() => {
    const light = matchMedia("(prefers-color-scheme: light)");
    const apply = () => {
      const now = theme === "system" ? (light.matches ? "light" : "dark") : theme;
      document.documentElement.dataset.theme = now;
    };
    void getCurrentWindow().setTheme(theme === "system" ? null : theme).then(apply, apply);
    apply();
    light.addEventListener("change", apply);
    return () => light.removeEventListener("change", apply);
  }, [theme]);
}

function useNarrow() {
  useEffect(() => {
    const narrow = matchMedia(`(max-width: ${NARROW - 1}px)`);
    const apply = () =>
      useLayout.getState().set({ narrow: narrow.matches, narrowSidebar: false, narrowInspector: false });
    apply();
    narrow.addEventListener("change", apply);
    return () => narrow.removeEventListener("change", apply);
  }, []);
}

const isField = (target: EventTarget | null) => target instanceof HTMLInputElement || target instanceof HTMLTextAreaElement;

function useKeys() {
  useEffect(() => {
    const onKey = (event: KeyboardEvent) => {
      const { toggleSidebar, toggleInspector } = useLayout.getState();
      const key = event.key.toLowerCase();
      const free = useDialogs.getState().dialog === null;
      if (event.key === "F5" || (event.ctrlKey && key === "r")) {
        if (free) scanEverything();
      } else if (!event.ctrlKey || event.altKey) {
        return;
      } else if (key === "f") {
        const field = document.querySelector<HTMLInputElement>("#search");
        if (free) field?.focus();
        if (free) field?.select();
      } else if (key === "b" && free) toggleSidebar();
      else if (key === "i" && free) toggleInspector();
      else if (key === "," && free) useDialogs.getState().open({ name: "settings" });
      else if (key === "a" && !isField(event.target)) {
        // Selecting all text of the window makes no sense.
      } else return;
      event.preventDefault();
    };
    // The browser's own menu has nothing in it that helps here.
    const onMenu = (event: MouseEvent) => {
      if (!isField(event.target)) event.preventDefault();
    };
    window.addEventListener("keydown", onKey);
    window.addEventListener("contextmenu", onMenu);
    return () => {
      window.removeEventListener("keydown", onKey);
      window.removeEventListener("contextmenu", onMenu);
    };
  }, []);
}

export function App() {
  useBackend();
  useTheme();
  useNarrow();
  useKeys();
  return (
    <TooltipProvider delayDuration={450} skipDelayDuration={200}>
      <div className="flex h-full flex-col">
        <TitleBar />
        <div className="flex min-h-0 flex-1">
          <Sidebar />
          <Browser />
          <Inspector />
        </div>
      </div>
      <Dialogs />
      <DropArea />
      <DragGhost />
      <Toaster
        position="bottom-center"
        gap={8}
        visibleToasts={2}
        style={{ fontFamily: "inherit" }}
        toastOptions={{
          unstyled: true,
          classNames: {
            toast: "flex w-[356px] items-start gap-2.5 rounded-lg bg-raised px-3.5 py-3 text-sm text-ink shadow-[0_0_0_1px_var(--line),var(--shade)]",
            icon: "mt-px shrink-0 [&>svg]:size-[18px]",
            title: "font-medium break-words",
            content: "min-w-0 flex-1",
            error: "[&_[data-icon]]:text-danger",
            warning: "[&_[data-icon]]:text-warn",
          },
        }}
      />
    </TooltipProvider>
  );
}
