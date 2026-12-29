import { ClockCounterClockwise, CopySimple, SquaresFour, Star, WarningDiamond, type Icon } from "@phosphor-icons/react";
import { Tooltip } from "@/components/ui/tooltip";
import { DROP_FAVORITES, useDrag } from "@/features/browser/drag";
import { Resizer } from "@/features/shell/resizer";
import { KINDS } from "@/lib/api";
import { formatCount } from "@/lib/format";
import { colorOf, KIND_INFO } from "@/lib/kinds";
import { cn } from "@/lib/utils";
import { useBrowse, type View } from "@/stores/browse";
import { isSidebarOpen, SIDEBAR, useLayout } from "@/stores/layout";
import { CollectionList } from "./collection-list";
import { LibraryList } from "./library-list";
import { ScanBar } from "./scan-bar";

interface Entry {
  view: View;
  label: string;
  icon: Icon;
  color?: string;
}

export const VIEWS: Entry[] = [
  { view: "all", label: "All assets", icon: SquaresFour },
  { view: "favorites", label: "Favorites", icon: Star },
  ...KINDS.map((kind) => ({
    view: kind,
    label: KIND_INFO[kind].many,
    icon: KIND_INFO[kind].icon,
    color: colorOf(kind),
  })),
  { view: "recent", label: "Recently added", icon: ClockCounterClockwise },
  { view: "copies", label: "Duplicates", icon: CopySimple },
  { view: "broken", label: "Needs attention", icon: WarningDiamond },
];

function ViewEntry({ view, label, icon: Sign, color, open }: Entry & { open: boolean }) {
  const active = useBrowse((now) => now.view === view);
  const count = useBrowse((now) => {
    if (!now.counts) return null;
    if (view === "all" || view === "favorites" || view === "recent" || view === "copies" || view === "broken") return now.counts[view];
    return now.counts.kinds[view] ?? 0;
  });
  const drop = view === "favorites" ? DROP_FAVORITES : undefined;
  const over = useDrag((now) => drop !== undefined && now.drag?.over === drop);
  const button = (
    <button
      type="button"
      data-drop={drop}
      aria-current={active ? "page" : undefined}
      aria-label={label}
      onClick={() => useBrowse.getState().show(view)}
      className={cn(
        "flex h-7 w-full items-center gap-2.5 rounded-md px-2 text-left -outline-offset-2 transition-colors duration-75",
        active ? "bg-active text-ink" : "text-ink-2 hover:bg-hover hover:text-ink",
        !open && "justify-center",
        over && "bg-active text-ink shadow-[inset_0_0_0_2px_var(--chalk)]",
      )}
    >
      <Sign size={16} weight={active ? "fill" : "regular"} style={{ color }} className="shrink-0" />
      {open && (
        <>
          <span className="min-w-0 flex-1 truncate font-medium">{label}</span>
          {count !== null && count > 0 && (
            <span className={cn("data text-xs", view === "broken" ? "font-medium text-warn" : "text-ink-3")}>
              {formatCount(count)}
            </span>
          )}
        </>
      )}
    </button>
  );
  return open ? button : <Tooltip side="right" text={count ? `${label}, ${formatCount(count)}` : label}>{button}</Tooltip>;
}

export function Sidebar() {
  const open = useLayout(isSidebarOpen);
  const width = useLayout((now) => now.sidebarWidth);
  return (
    <aside
      aria-label="Sidebar"
      style={{ width: open ? width : SIDEBAR.rail }}
      className="relative flex shrink-0 flex-col bg-panel"
    >
      <div data-drop-scroll className="min-h-0 flex-1 overflow-x-hidden overflow-y-auto [scrollbar-gutter:stable] pt-1 pb-3 pl-2">
        <nav aria-label="Categories" className={cn("flex flex-col gap-px", !open && "-mr-1")}>
          {VIEWS.map((entry, index) => (
            <div key={entry.view} className={cn((index === 2 || entry.view === "recent") && "mt-2")}>
              <ViewEntry {...entry} open={open} />
            </div>
          ))}
        </nav>
        <CollectionList open={open} />
        <LibraryList open={open} />
      </div>
      <ScanBar open={open} />
      {open && (
        <Resizer
          side="right"
          label="Width of the sidebar"
          width={width}
          {...SIDEBAR}
          onChange={(sidebarWidth) => useLayout.getState().set({ sidebarWidth })}
        />
      )}
    </aside>
  );
}
