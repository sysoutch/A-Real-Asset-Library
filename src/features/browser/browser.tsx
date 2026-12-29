import { ArrowDown, ArrowUp } from "@phosphor-icons/react";
import { useVirtualizer } from "@tanstack/react-virtual";
import { useEffect, useLayoutEffect, useMemo, useRef, useState, type KeyboardEvent, type MouseEvent } from "react";
import { RightClickMenu } from "@/components/ui/menu";
import { copyPaths, openAsset, toggleFavorites } from "@/lib/actions";
import type { SortBy } from "@/lib/api";
import { cn } from "@/lib/utils";
import { useBrowse, useRows } from "@/stores/browse";
import { useDialogs } from "@/stores/dialogs";
import { useLayout } from "@/stores/layout";
import { useLibraries } from "@/stores/libraries";
import { beginDrag } from "./drag";
import { AssetMenu } from "./asset-menu";
import { Empty } from "./empty";
import { CAPTION, Line, LIST_COLUMNS, LIST_ROW, Tile } from "./tile";
import { SORTS, Toolbar } from "./toolbar";

const GAP = 14;
const EDGE = 20;
/** As in styles.css. The head of the list has none, but its columns have to match. */
const SCROLLBAR = 12;

function ListHead() {
  const sort = useBrowse((now) => now.sort);
  const descending = useBrowse((now) => now.descending);
  const view = useBrowse((now) => now.view);
  const head = (by: SortBy | null, label: string, className?: string) => {
    const Way = descending ? ArrowDown : ArrowUp;
    if (!by) return <span className={className}>{label}</span>;
    const first = SORTS.find((one) => one.sort === by)?.descending ?? false;
    return (
      <button
        type="button"
        onClick={() => useBrowse.getState().order(by, sort === by ? !descending : first)}
        className={cn("flex items-center gap-1 rounded-sm text-left hover:text-ink", sort === by && "text-ink", className)}
      >
        {label}
        {sort === by && <Way size={11} />}
      </button>
    );
  };
  return (
    <div className="shrink-0 border-b" style={{ padding: `0 ${EDGE - 12 + SCROLLBAR}px 0 ${EDGE - 12}px` }}>
      <div className={cn(LIST_COLUMNS, "h-8 text-xs font-medium text-ink-3")}>
        <span />
        {head("name", "Name")}
        {head(null, "Folder", "hidden @xl:block")}
        {head("kind", "Category")}
        {head(null, "Format")}
        {head(view === "model" ? "triangles" : "pixels", view === "model" ? "Triangles" : "Detail", "hidden justify-end @3xl:flex")}
        {head("size", "Size", "hidden justify-end @3xl:flex")}
        {head("modified", "Changed", "hidden justify-end @5xl:flex")}
      </div>
    </div>
  );
}

function Assets({ ids }: { ids: number[] }) {
  const scroller = useRef<HTMLDivElement>(null);
  const [width, setWidth] = useState(0);
  const display = useLayout((now) => now.display);
  const tile = useLayout((now) => now.tile);
  const rows = useRows((now) => now.rows);
  const selected = useBrowse((now) => now.selected);
  const focused = useBrowse((now) => now.focused);
  const place = useBrowse((now) => `${now.view} ${JSON.stringify(now.scope)} ${now.text} ${now.sort} ${now.descending}`);

  useLayoutEffect(() => {
    const box = scroller.current!;
    const measure = () => setWidth(box.clientWidth);
    measure();
    const watch = new ResizeObserver(measure);
    watch.observe(box);
    return () => watch.disconnect();
  }, []);

  const grid = display === "grid";
  const room = Math.max(width - EDGE * 2, 1);
  // As many as fit, then a little wider so that they fill the row.
  const columns = grid ? Math.max(1, Math.floor((room + GAP) / (tile + GAP))) : 1;
  const size = Math.floor((room - GAP * (columns - 1)) / columns);
  const height = grid ? size + CAPTION + GAP : LIST_ROW;

  const list = useVirtualizer({
    count: Math.ceil(ids.length / columns),
    getScrollElement: () => scroller.current,
    estimateSize: () => height,
    overscan: grid ? 2 : 10,
    paddingStart: grid ? 4 : 6,
    paddingEnd: EDGE,
  });
  useLayoutEffect(() => list.measure(), [list, height]);
  useLayoutEffect(() => void scroller.current?.scrollTo({ top: 0 }), [place]);

  const jump = useBrowse((now) => now.jump);
  useEffect(() => {
    const at = ids.indexOf(jump.id);
    if (at >= 0) list.scrollToIndex(Math.floor(at / columns), { align: "center" });
    // Only when somebody asks to go there, not when the list changes later.
  }, [jump]);

  const lines = list.getVirtualItems();
  const visible = useMemo(() => {
    const first = lines[0]?.index ?? 0;
    const last = lines[lines.length - 1]?.index ?? -1;
    return ids.slice(first * columns, (last + 1) * columns);
  }, [ids, lines, columns]);
  useEffect(() => useRows.getState().want(visible), [visible, rows]);

  const idAt = (event: MouseEvent) => {
    const cell = (event.target as HTMLElement).closest<HTMLElement>("[data-id]");
    return cell ? Number(cell.dataset.id) : null;
  };

  const onKey = (event: KeyboardEvent) => {
    const { select, selectAll, selectNone } = useBrowse.getState();
    if (event.ctrlKey && event.key.toLowerCase() === "a") {
      selectAll();
    } else if (event.ctrlKey && event.key.toLowerCase() === "c") {
      if (selected.size > 0) void copyPaths([...selected]);
    } else if (!event.ctrlKey && event.key.toLowerCase() === "f") {
      if (selected.size > 0) toggleFavorites([...selected]);
    } else if (!event.ctrlKey && event.key.toLowerCase() === "t") {
      if (selected.size > 0) useDialogs.getState().open({ name: "tags", ids: [...selected] });
    } else if (event.key === "Escape") {
      selectNone();
    } else if ((event.key === "Enter" || event.key === " ") && focused !== null) {
      const asset = rows.get(focused);
      if (asset && event.key === "Enter") openAsset(asset);
      else if (asset && asset.picture && !asset.missing) {
        useDialogs.getState().open({ name: "look", id: asset.id });
      }
    } else {
      const page = Math.max(1, Math.floor((scroller.current?.clientHeight ?? 0) / height)) * columns;
      const steps: Record<string, number> = {
        ArrowLeft: grid ? -1 : 0,
        ArrowRight: grid ? 1 : 0,
        ArrowUp: -columns,
        ArrowDown: columns,
        PageUp: -page,
        PageDown: page,
        Home: -ids.length,
        End: ids.length,
      };
      const step = steps[event.key];
      if (!step) return;
      const from = focused === null ? -1 : ids.indexOf(focused);
      const last = ids.length - 1;
      let to = from < 0 ? 0 : Math.min(Math.max(from + step, 0), last);
      // Up and down stay in their column, or do nothing at the edge.
      if ((event.key === "ArrowUp" && from >= 0 && from < columns)) to = from;
      select(ids[to], event.shiftKey ? "range" : "one");
      list.scrollToIndex(Math.floor(to / columns), { align: "auto" });
    }
    event.preventDefault();
  };

  return (
    <div className="@container flex min-h-0 flex-1 flex-col">
      {!grid && <ListHead />}
      <RightClickMenu
        trigger={
          <div
            ref={scroller}
            id="assets"
            role="listbox"
            aria-multiselectable
            aria-label="Assets"
            aria-activedescendant={focused !== null ? `asset-${focused}` : undefined}
            tabIndex={0}
            onKeyDown={onKey}
            onPointerDown={(event) => {
              const id = idAt(event);
              if (id !== null && event.button === 0) beginDrag(id, event);
            }}
            onClick={(event) => {
              const id = idAt(event);
              if (id !== null && (event.target as HTMLElement).closest("[data-star]")) return toggleFavorites([id]);
              const { select, selectNone } = useBrowse.getState();
              if (id === null) selectNone();
              else select(id, event.shiftKey ? "range" : event.ctrlKey ? "toggle" : "one");
            }}
            onDoubleClick={(event) => {
              const asset = rows.get(idAt(event) ?? -1);
              if ((event.target as HTMLElement).closest("[data-star]")) return;
              if (asset && !event.ctrlKey && !event.shiftKey) openAsset(asset);
            }}
            onContextMenu={(event) => {
              const id = idAt(event);
              if (id === null) {
                // There is nothing to do with the space between.
                event.preventDefault();
              } else if (!selected.has(id)) {
                useBrowse.getState().select(id);
              }
            }}
            className="min-h-0 flex-1 overflow-y-scroll outline-none"
          >
            <div className="relative" style={{ height: list.getTotalSize() }}>
              {width > 0 &&
                lines.map((line) => (
                  <div
                    key={line.key}
                    className="absolute inset-x-0 top-0"
                    style={{
                      transform: `translateY(${line.start}px)`,
                      ...(grid
                        ? { display: "grid", gap: GAP, gridTemplateColumns: `repeat(${columns}, ${size}px)`, padding: `0 ${EDGE}px` }
                        : { padding: `0 ${EDGE - 12}px` }),
                    }}
                  >
                    {ids.slice(line.index * columns, (line.index + 1) * columns).map((id) => {
                      const cell = { id, asset: rows.get(id), selected: selected.has(id), focused: focused === id };
                      return grid ? <Tile key={id} {...cell} size={size} /> : <Line key={id} {...cell} />;
                    })}
                  </div>
                ))}
            </div>
          </div>
        }
      >
        <AssetMenu />
      </RightClickMenu>
    </div>
  );
}

export function Browser() {
  const ids = useBrowse((now) => now.ids);
  const libraries = useLibraries((now) => now.libraries);
  const first = libraries !== null && libraries.length === 0;
  return (
    <main className="flex min-w-0 flex-1 flex-col bg-ground">
      {!first && <Toolbar />}
      {ids && ids.length > 0 && !first && <Assets ids={ids} />}
      {(first || ids?.length === 0) && <Empty first={first} />}
    </main>
  );
}
