import { GearSix, MagnifyingGlass, Minus, SidebarSimple, Square, X } from "@phosphor-icons/react";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { useEffect, useRef, useState } from "react";
import { Button } from "@/components/ui/button";
import { Tooltip } from "@/components/ui/tooltip";
import { cn } from "@/lib/utils";
import { useBrowse } from "@/stores/browse";
import { useDialogs } from "@/stores/dialogs";
import { isInspectorOpen, isSidebarOpen, useLayout } from "@/stores/layout";
import { useLibraries } from "@/stores/libraries";

/** Long enough not to ask after each letter. */
const TYPING = 120;

function Logo() {
  return (
    <svg viewBox="184 176 656 688" className="h-[18px]" aria-hidden>
      <path d="M512 176 840 340 512 504 184 340Z" fill="var(--chalk)" />
      <path d="M184 412 512 576 840 412V500L512 664 184 500Z" fill="var(--model)" />
      <path d="M184 564 512 728 840 564V612L512 776 184 612Z" fill="var(--texture)" />
      <path d="M184 676 512 840 840 676V700L512 864 184 700Z" fill="var(--material)" />
    </svg>
  );
}

function Search() {
  const text = useBrowse((now) => now.text);
  const [typed, setTyped] = useState(text);
  const field = useRef<HTMLInputElement>(null);
  const timer = useRef<number>(undefined);

  // The search can also be cleared from elsewhere.
  useEffect(() => setTyped(text), [text]);

  const search = (value: string, wait = TYPING) => {
    setTyped(value);
    clearTimeout(timer.current);
    timer.current = window.setTimeout(() => useBrowse.getState().search(value.trim()), wait);
  };

  return (
    <div className="relative w-full max-w-[480px] min-w-32">
      <MagnifyingGlass size={14} className="pointer-events-none absolute top-1/2 left-2.5 -translate-y-1/2 text-ink-3" />
      <input
        ref={field}
        id="search"
        value={typed}
        placeholder="Search names, folders, tags and notes"
        aria-label="Search"
        spellCheck={false}
        autoComplete="off"
        onChange={(event) => search(event.target.value)}
        onKeyDown={(event) => {
          if (event.key === "Escape") {
            if (typed) search("", 0);
            else field.current?.blur();
            event.stopPropagation();
          } else if (event.key === "ArrowDown" || event.key === "Enter") {
            document.getElementById("assets")?.focus();
            event.preventDefault();
          }
        }}
        className="h-7 w-full rounded-md bg-ground pr-8 pl-8 text-sm text-ink shadow-[inset_0_0_0_1px_var(--line-soft)] outline-none select-text placeholder:text-ink-3 focus:shadow-[inset_0_0_0_1px_var(--ink-3)]"
      />
      {typed && (
        <button
          type="button"
          aria-label="Clear search"
          onClick={() => {
            search("", 0);
            field.current?.focus();
          }}
          className="absolute top-1/2 right-1 flex size-5 -translate-y-1/2 items-center justify-center rounded-sm text-ink-3 hover:bg-hover hover:text-ink"
        >
          <X size={12} />
        </button>
      )}
    </div>
  );
}

function WindowButtons() {
  const [large, setLarge] = useState(false);
  useEffect(() => {
    const own = getCurrentWindow();
    const look = () => void own.isMaximized().then(setLarge);
    look();
    const stop = own.onResized(look);
    return () => void stop.then((end) => end());
  }, []);
  const style = "flex h-11 w-[46px] items-center justify-center text-ink-2 transition-colors duration-100";
  return (
    <div className="flex shrink-0">
      <button type="button" tabIndex={-1} aria-label="Minimize" onClick={() => void getCurrentWindow().minimize()} className={cn(style, "hover:bg-hover hover:text-ink")}>
        <Minus size={14} />
      </button>
      <button type="button" tabIndex={-1} aria-label={large ? "Restore" : "Maximize"} onClick={() => void getCurrentWindow().toggleMaximize()} className={cn(style, "hover:bg-hover hover:text-ink")}>
        {large ? (
          <svg width="12" height="12" viewBox="0 0 12 12" fill="none" stroke="currentColor">
            <path d="M1 3.5h7.5V11H1zM3.5 3.5V1H11v7.5H8.5" />
          </svg>
        ) : (
          <Square size={12} />
        )}
      </button>
      <button type="button" tabIndex={-1} aria-label="Close window" onClick={() => void getCurrentWindow().close()} className={cn(style, "hover:bg-[#c42b1c] hover:text-white")}>
        <X size={14} />
      </button>
    </div>
  );
}

export function TitleBar() {
  const sidebar = useLayout(isSidebarOpen);
  const inspector = useLayout(isInspectorOpen);
  const width = useLayout((now) => now.sidebarWidth);
  const narrow = useLayout((now) => now.narrow);
  const empty = useLibraries((now) => !now.libraries?.length);
  const { toggleSidebar, toggleInspector } = useLayout.getState();
  return (
    <header data-tauri-drag-region className="flex h-11 shrink-0 items-center bg-panel">
      <div
        data-tauri-drag-region
        style={{ width: sidebar && !narrow ? width : undefined }}
        className="flex shrink-0 items-center gap-2 pr-2 pl-4"
      >
        <Logo />
        {!narrow && <span data-tauri-drag-region className="text-base font-semibold whitespace-nowrap">A Real Asset Library</span>}
        <Tooltip text={sidebar ? "Make the sidebar small" : "Show the sidebar"} keys="Ctrl B">
          <Button variant="ghost" size="icon" aria-label="Sidebar" aria-expanded={sidebar} onClick={toggleSidebar} className="ml-auto">
            <SidebarSimple size={16} />
          </Button>
        </Tooltip>
      </div>
      <div data-tauri-drag-region className="flex min-w-0 flex-1 items-center gap-1 px-2">
        <Search />
        <div data-tauri-drag-region className="h-full flex-1 self-stretch" />
        <Tooltip text="Settings" keys="Ctrl ,">
          <Button variant="ghost" size="icon" aria-label="Settings" onClick={() => useDialogs.getState().open({ name: "settings" })}>
            <GearSix size={16} />
          </Button>
        </Tooltip>
        <Tooltip text={inspector ? "Hide details" : "Show details"} keys="Ctrl I">
          <Button variant="ghost" size="icon" aria-label="Details" disabled={empty} aria-expanded={inspector && !empty} onClick={toggleInspector}>
            <SidebarSimple size={16} className="-scale-x-100" />
          </Button>
        </Tooltip>
      </div>
      <WindowButtons />
    </header>
  );
}
