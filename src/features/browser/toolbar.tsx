import {
  ArrowDown, ArrowUp, CaretDown, CaretRight, Funnel, GridFour, ImageSquare, List, X,
} from "@phosphor-icons/react";
import { Button } from "@/components/ui/button";
import { Choice, Slider } from "@/components/ui/controls";
import { Menu, MenuCheck, MenuItem, MenuLine, MenuTitle } from "@/components/ui/menu";
import { Tooltip } from "@/components/ui/tooltip";
import { VIEWS } from "@/features/sidebar/sidebar";
import type { SortBy } from "@/lib/api";
import { formatCount, lastPart } from "@/lib/format";
import { hasFilters, useBrowse, type Scope } from "@/stores/browse";
import { TILE, useLayout } from "@/stores/layout";
import { findRoot, useLibraries } from "@/stores/libraries";

export const SORTS: { sort: SortBy; label: string; descending: boolean }[] = [
  { sort: "name", label: "Name", descending: false },
  { sort: "kind", label: "Category", descending: false },
  { sort: "added", label: "Date added", descending: true },
  { sort: "modified", label: "Date changed", descending: true },
  { sort: "size", label: "File size", descending: true },
  { sort: "pixels", label: "Resolution", descending: true },
];

const RESOLUTIONS = [
  { pixels: 1024, label: "1K and larger" },
  { pixels: 2048, label: "2K and larger" },
  { pixels: 4096, label: "4K and larger" },
  { pixels: 8192, label: "8K and larger" },
];

/** Where we are. Each part leads back to it. */
function Place() {
  const scope = useBrowse((now) => now.scope);
  const libraries = useLibraries((now) => now.libraries);
  const library = libraries?.find((library) => library.id === scope.libraryId);
  if (!library) return null;
  const parts: { label: string; scope: Scope }[] = [{ label: library.name, scope: { libraryId: library.id } }];
  const root = findRoot(libraries, scope.rootId);
  if (root) {
    const at = { libraryId: library.id, rootId: root.id };
    parts.push({ label: lastPart(root.path), scope: at });
    const names = scope.folder?.split("/") ?? [];
    names.forEach((label, index) =>
      parts.push({ label, scope: { ...at, folder: names.slice(0, index + 1).join("/") } }),
    );
  }
  return (
    <nav aria-label="Place" className="flex min-w-0 items-center text-ink-3">
      {parts.map((part, index) => (
        <span key={index} className="flex min-w-0 items-center last:shrink-0 last:max-w-full">
          {index > 0 && <CaretRight size={10} className="mx-1 shrink-0" />}
          <button
            type="button"
            onClick={() => useBrowse.getState().enter(part.scope)}
            className="truncate rounded-sm hover:text-ink"
          >
            {part.label}
          </button>
        </span>
      ))}
      <Tooltip text="Leave this library">
        <button type="button" aria-label="Show all libraries" onClick={() => useBrowse.getState().enter({})} className="ml-1 flex size-5 shrink-0 items-center justify-center rounded-sm hover:bg-hover hover:text-ink">
          <X size={11} />
        </button>
      </Tooltip>
    </nav>
  );
}

function Filters() {
  const formats = useBrowse((now) => now.formats);
  const minPixels = useBrowse((now) => now.minPixels);
  const counts = useBrowse((now) => now.formatCounts);
  const { filter } = useBrowse.getState();
  const active = formats.length + (minPixels ? 1 : 0);
  return (
    <Menu
      align="end"
      trigger={
        <Button variant="ghost" size="sm" aria-label="Filter">
          <Funnel size={15} weight={active ? "fill" : "regular"} />
          <span className="hidden @2xl:inline">Filter</span>
          {active > 0 && <span className="data rounded-sm bg-chalk px-1 text-xs font-semibold text-on-chalk">{active}</span>}
        </Button>
      }
    >
      <MenuTitle>Resolution</MenuTitle>
      {RESOLUTIONS.map(({ pixels, label }) => (
        <MenuCheck
          key={pixels}
          stay
          checked={minPixels === pixels}
          onSelect={() => filter({ minPixels: minPixels === pixels ? null : pixels })}
        >
          {label}
        </MenuCheck>
      ))}
      <MenuLine />
      <MenuTitle>Format</MenuTitle>
      {counts.map(({ id, label, count }) => (
        <MenuCheck
          key={id}
          stay
          checked={formats.includes(id)}
          end={formatCount(count)}
          onSelect={() =>
            filter({ formats: formats.includes(id) ? formats.filter((other) => other !== id) : [...formats, id] })
          }
        >
          {label}
        </MenuCheck>
      ))}
      {counts.length === 0 && <div className="px-2 pb-1.5 text-ink-3">Nothing here to filter</div>}
      {active > 0 && (
        <>
          <MenuLine />
          <MenuItem icon={<X size={14} />} onSelect={() => filter({ formats: [], minPixels: null })}>
            Remove filters
          </MenuItem>
        </>
      )}
    </Menu>
  );
}

function Sorting() {
  const sort = useBrowse((now) => now.sort);
  const descending = useBrowse((now) => now.descending);
  const { order } = useBrowse.getState();
  const Way = descending ? ArrowDown : ArrowUp;
  const label = SORTS.find((one) => one.sort === sort)?.label;
  return (
    <Menu
      align="end"
      trigger={
        <Button variant="ghost" size="sm" aria-label={`Sorted by ${label}`}>
          <Way size={14} />
          <span className="hidden @2xl:inline">{label}</span>
          <CaretDown size={10} />
        </Button>
      }
    >
      {SORTS.map((one) => (
        <MenuCheck key={one.sort} checked={sort === one.sort} onSelect={() => order(one.sort, one.descending)}>
          {one.label}
        </MenuCheck>
      ))}
      <MenuLine />
      <MenuCheck checked={!descending} onSelect={() => order(sort, false)}>
        {sort === "name" || sort === "kind" ? "A to Z" : sort === "size" || sort === "pixels" ? "Smallest first" : "Oldest first"}
      </MenuCheck>
      <MenuCheck checked={descending} onSelect={() => order(sort, true)}>
        {sort === "name" || sort === "kind" ? "Z to A" : sort === "size" || sort === "pixels" ? "Largest first" : "Newest first"}
      </MenuCheck>
    </Menu>
  );
}

export function Toolbar() {
  const view = useBrowse((now) => now.view);
  const count = useBrowse((now) => now.ids?.length);
  const picked = useBrowse((now) => now.selected.size);
  const filtered = useBrowse(hasFilters);
  const display = useLayout((now) => now.display);
  const tile = useLayout((now) => now.tile);
  const { set } = useLayout.getState();
  const title = VIEWS.find((entry) => entry.view === view)?.label;
  return (
    <div className="@container shrink-0">
      <div className="flex h-[60px] items-center gap-1 pr-3 pl-5">
        <div className="mr-2 min-w-0 flex-1">
          <div className="flex min-w-0 items-baseline gap-2">
            <h1 className="truncate text-lg font-semibold">{title}</h1>
            {count !== undefined && (
              <span role="status" className="data shrink-0 text-sm text-ink-3">
                {picked > 1 ? `${formatCount(picked)} of ${formatCount(count)}` : formatCount(count)}
              </span>
            )}
            {filtered && (
              <button type="button" onClick={() => useBrowse.getState().clearFilters()} className="shrink-0 truncate rounded-sm text-ink-2 underline decoration-line underline-offset-3 hover:text-ink">
                Show all
              </button>
            )}
          </div>
          <Place />
        </div>
        <Filters />
        <Sorting />
        <div className="mx-1 h-4 w-px shrink-0 bg-line" />
        {display === "grid" && (
          <div className="hidden items-center gap-1.5 pr-2 pl-1 @xl:flex">
            <ImageSquare size={13} className="text-ink-3" />
            <Slider label="Size of the thumbnails" value={tile} min={TILE.least} max={TILE.most} onChange={(tile) => set({ tile })} />
          </div>
        )}
        <Choice
          compact
          label="How assets are shown"
          value={display}
          onChange={(display) => set({ display })}
          options={[
            { value: "grid", label: "Grid", icon: <GridFour size={15} /> },
            { value: "list", label: "List", icon: <List size={15} /> },
          ]}
        />
      </div>
    </div>
  );
}
