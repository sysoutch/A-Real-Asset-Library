import { Funnel } from "@phosphor-icons/react";
import type { ReactNode } from "react";
import { Button } from "@/components/ui/button";
import { Popover } from "@/components/ui/popover";
import { formatCount } from "@/lib/format";
import { FILTER_MAPS } from "@/lib/maps";
import { cn } from "@/lib/utils";
import { useDialogs } from "@/stores/dialogs";
import { countFilters, NO_FILTERS, useBrowse, type Filters as Now, type View } from "@/stores/browse";

const RESOLUTIONS = [
  { value: 1024, label: "1K" },
  { value: 2048, label: "2K" },
  { value: 4096, label: "4K" },
  { value: 8192, label: "8K" },
];
/** No model has more, and it is still a whole number in the database. */
const NO_LIMIT = Number.MAX_SAFE_INTEGER;
const TRIANGLES: { value: [number, number]; label: string }[] = [
  { value: [0, 999], label: "Under 1K" },
  { value: [1000, 9_999], label: "1K to 10K" },
  { value: [10_000, 99_999], label: "10K to 100K" },
  { value: [100_000, NO_LIMIT], label: "Over 100K" },
];
const MEGABYTE = 1 << 20;
const SIZES = [
  { value: MEGABYTE, label: "1 MB" },
  { value: 10 * MEGABYTE, label: "10 MB" },
  { value: 100 * MEGABYTE, label: "100 MB" },
  { value: 1024 * MEGABYTE, label: "1 GB" },
];

/** More would push everything else out. The rest can be found with the search. */
const MOST_TAGS = 24;

const MIXED: View[] = ["all", "favorites", "recent", "broken", "copies"];
const WITH_MODELS: View[] = [...MIXED, "model", "scene", "animation"];
const WITH_MAPS: View[] = [...MIXED, "material", "decal"];
const WITH_PIXELS: View[] = [...MIXED, "material", "decal", "texture", "hdri", "reference"];

function Chip({ on, end, children, onClick }: { on: boolean; end?: number; children: ReactNode; onClick: () => void }) {
  return (
    <button
      type="button"
      aria-pressed={on}
      onClick={onClick}
      className={cn(
        "flex h-6 items-center gap-1.5 rounded-md px-2 transition-colors duration-75",
        on ? "bg-chalk text-on-chalk" : "bg-hover text-ink-2 hover:bg-active hover:text-ink",
      )}
    >
      {children}
      {end !== undefined && <span className={cn("data text-xs", on ? "opacity-65" : "text-ink-3")}>{formatCount(end)}</span>}
    </button>
  );
}

function Group({ title, end, children }: { title: string; end?: ReactNode; children: ReactNode }) {
  return (
    <section className="px-4 py-2.5">
      <div className="mb-1.5 flex justify-between">
        <h3 className="text-ink-3">{title}</h3>
        {end}
      </div>
      <div className="flex flex-wrap gap-1">{children}</div>
    </section>
  );
}

export function Filters() {
  const now = useBrowse((now) => now.filters);
  const view = useBrowse((now) => now.view);
  const formats = useBrowse((now) => now.formatCounts);
  const tags = useBrowse((now) => now.tagCounts);
  // Those that are on stay, also if nothing is left that has them.
  const shown = tags.filter((tag, index) => index < MOST_TAGS || now.tags.includes(tag.id));
  const active = countFilters(now);
  const change = (next: Partial<Now>) => useBrowse.getState().filter(next);
  const toggled = <T,>(list: T[], one: T) => (list.includes(one) ? list.filter((other) => other !== one) : [...list, one]);
  return (
    <Popover
      align="end"
      label="Filters"
      className="w-[316px] py-1.5"
      trigger={
        <Button variant="ghost" size="sm" aria-label="Filter">
          <Funnel size={15} weight={active ? "fill" : "regular"} />
          <span className="hidden @2xl:inline">Filter</span>
          {active > 0 && <span className="data rounded-sm bg-chalk px-1 text-xs font-semibold text-on-chalk">{active}</span>}
        </Button>
      }
    >
      {WITH_PIXELS.includes(view) && (
        <Group title="Resolution, at least">
          {RESOLUTIONS.map(({ value, label }) => (
            <Chip key={value} on={now.minPixels === value} onClick={() => change({ minPixels: now.minPixels === value ? null : value })}>
              {label}
            </Chip>
          ))}
          <Chip on={now.powerOfTwo} onClick={() => change({ powerOfTwo: !now.powerOfTwo })}>Power of two</Chip>
        </Group>
      )}
      {WITH_MAPS.includes(view) && (
        <Group title="Materials with">
          {FILTER_MAPS.map(({ map, label }) => (
            <Chip key={map} on={now.maps.includes(map)} onClick={() => change({ maps: toggled(now.maps, map) })}>{label}</Chip>
          ))}
        </Group>
      )}
      {WITH_MODELS.includes(view) && (
        <>
          <Group title="Triangles">
            {TRIANGLES.map(({ value, label }) => {
              const on = now.triangles?.[0] === value[0];
              return <Chip key={label} on={on} onClick={() => change({ triangles: on ? null : value })}>{label}</Chip>;
            })}
          </Group>
          <Group title="Models with">
            <Chip on={now.animated} onClick={() => change({ animated: !now.animated })}>Animation</Chip>
            <Chip on={now.rigged} onClick={() => change({ rigged: !now.rigged })}>Skeleton</Chip>
          </Group>
        </>
      )}
      <Group
        title="Tags"
        end={tags.length > 0 && <button type="button" onClick={() => useDialogs.getState().open({ name: "manageTags" })} className="rounded-sm text-ink-3 hover:text-ink">Manage</button>}
      >
        {shown.map(({ id, name, count }) => (
          <Chip key={id} on={now.tags.includes(id)} end={count} onClick={() => change({ tags: toggled(now.tags, id), untagged: false })}>
            <span className="max-w-40 truncate">{name}</span>
          </Chip>
        ))}
        <Chip on={now.untagged} onClick={() => change({ untagged: !now.untagged, tags: [] })}>Without tags</Chip>
        <Chip on={now.noted} onClick={() => change({ noted: !now.noted })}>With a note</Chip>
      </Group>
      <Group title="File size, at least">
        {SIZES.map(({ value, label }) => (
          <Chip key={value} on={now.minSize === value} onClick={() => change({ minSize: now.minSize === value ? null : value })}>{label}</Chip>
        ))}
      </Group>
      {formats.length > 0 && (
        <Group title="Format">
          {formats.map(({ id, label, count }) => (
            <Chip key={id} on={now.formats.includes(id)} end={count} onClick={() => change({ formats: toggled(now.formats, id) })}>{label}</Chip>
          ))}
        </Group>
      )}
      <div className="sticky -bottom-1.5 mt-1 -mb-1.5 border-t bg-raised px-4 py-2.5">
        <Button size="sm" className="w-full" disabled={active === 0} onClick={() => change(NO_FILTERS)}>Remove filters</Button>
      </div>
    </Popover>
  );
}
