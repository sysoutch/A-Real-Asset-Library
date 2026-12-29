import { LinkBreak, Star, Warning } from "@phosphor-icons/react";
import { memo } from "react";
import { Picture } from "@/components/picture";
import type { Asset } from "@/lib/api";
import { countOf, formatDay, formatDetail, formatSize, lastPart } from "@/lib/format";
import { colorOf, KIND_INFO } from "@/lib/kinds";
import { cn } from "@/lib/utils";

export interface CellProps {
  asset: Asset | undefined;
  id: number;
  selected: boolean;
  focused: boolean;
}

/** The part below the picture. */
export const CAPTION = 42;

function Sign({ asset }: { asset: Asset }) {
  if (asset.missing) return <LinkBreak size={14} weight="bold" className="shrink-0 text-danger" aria-label="Missing" />;
  if (asset.lostRefs > 0) return <Warning size={14} weight="fill" className="shrink-0 text-warn" aria-label="Needs files that are missing" />;
  if (asset.faulty) return <Warning size={14} weight="fill" className="shrink-0 text-warn" aria-label="Damaged or wrongly named" />;
  return null;
}

/** The list works with keys, F for this one, so it is only for the mouse. */
function Favorite({ on, className }: { on: boolean; className?: string }) {
  return (
    <span
      data-star
      aria-hidden
      title={on ? "Remove from favorites (F)" : "Add to favorites (F)"}
      className={cn("flex size-6 items-center justify-center rounded-md", !on && "opacity-0 group-hover:opacity-100", className)}
    >
      <Star size={14} weight={on ? "fill" : "bold"} />
    </span>
  );
}

export const Tile = memo(function Tile({ asset, id, selected, focused, size }: CellProps & { size: number }) {
  if (!asset) return <div className="rounded-md bg-panel" style={{ height: size }} />;
  const { icon: Kind } = KIND_INFO[asset.kind];
  return (
    <div
      id={`asset-${id}`}
      data-id={id}
      role="option"
      aria-selected={selected}
      aria-label={asset.name}
      title={asset.folder ? `${asset.folder}/${asset.name}` : asset.name}
      className="group"
    >
      <div
        style={{ height: size }}
        className={cn(
          "relative overflow-hidden rounded-md bg-panel transition-[background-color] duration-75 group-hover:bg-raised",
          "after:pointer-events-none after:absolute after:inset-0 after:rounded-md",
          selected
            ? "after:shadow-[inset_0_0_0_2px_var(--chalk),inset_0_0_0_3px_var(--ground)]"
            : focused
              ? "after:shadow-[inset_0_0_0_1px_var(--ink-3)]"
              : "after:shadow-[inset_0_0_0_1px_color-mix(in_srgb,var(--ink)_7%,transparent)]",
          asset.missing && "opacity-55",
        )}
      >
        <Picture asset={asset} side={320} icon={Math.round(Math.min(size * 0.34, 72))} />
        <Favorite on={asset.favorite} className="absolute top-1.5 right-1.5 z-10 bg-black/55 text-white hover:bg-black/75" />
      </div>
      <div className="px-0.5 pt-1.5" style={{ height: CAPTION }}>
        <div className="flex items-center gap-1.5">
          <Kind size={13} weight="fill" style={{ color: colorOf(asset.kind) }} className="shrink-0" />
          <span className={cn("data min-w-0 flex-1 truncate font-medium", selected ? "text-ink" : "text-ink-2 group-hover:text-ink")}>
            {asset.name}
          </span>
          <Sign asset={asset} />
        </div>
        <div className="data flex justify-between gap-2 text-xs text-ink-3">
          <span className="flex min-w-0 gap-1.5">
            <span className="shrink-0 font-medium">{asset.maps ? countOf(asset.maps, "map") : asset.formatLabel}</span>
            {/* Many assets share a name. Their folder tells them apart. */}
            <span className="truncate">{lastPart(asset.folder)}</span>
          </span>
          <span className="shrink-0">{formatDetail(asset) ?? formatSize(asset.size)}</span>
        </div>
      </div>
    </div>
  );
});

/** Columns of the list. Those on the right go first when there is no room. */
export const LIST_COLUMNS =
  "grid grid-cols-[32px_minmax(90px,1fr)_96px_52px] items-center gap-3 px-3 @xl:grid-cols-[32px_minmax(140px,1.6fr)_minmax(90px,1fr)_104px_88px] @3xl:grid-cols-[32px_minmax(160px,1.6fr)_minmax(110px,1fr)_104px_96px_92px_68px] @5xl:grid-cols-[32px_minmax(160px,1.6fr)_minmax(120px,1.2fr)_104px_96px_92px_68px_100px]";
export const LIST_ROW = 36;

export const Line = memo(function Line({ asset, id, selected, focused }: CellProps) {
  if (!asset) return <div style={{ height: LIST_ROW }} />;
  const { icon: Kind, one } = KIND_INFO[asset.kind];
  return (
    <div
      id={`asset-${id}`}
      data-id={id}
      role="option"
      aria-selected={selected}
      style={{ height: LIST_ROW - 2 }}
      className={cn(
        LIST_COLUMNS,
        "group rounded-md text-ink-2",
        selected ? "bg-active text-ink" : "hover:bg-panel",
        focused && "shadow-[inset_0_0_0_1px_var(--ink-3)]",
      )}
    >
      <div className={cn("size-7 overflow-hidden rounded-sm bg-panel", asset.missing && "opacity-55")}>
        <Picture asset={asset} side={320} icon={18} />
      </div>
      <div className="flex min-w-0 items-center gap-2">
        <span title={asset.name} className="truncate font-medium text-ink">{asset.name}</span>
        <Sign asset={asset} />
        <Favorite on={asset.favorite} className="-my-1 ml-auto shrink-0 text-ink-2 hover:text-ink" />
      </div>
      <span title={asset.folder} className="data hidden truncate text-ink-3 @xl:block">{asset.folder}</span>
      <span className="flex items-center gap-1.5 truncate">
        <Kind size={13} weight="fill" style={{ color: colorOf(asset.kind) }} className="shrink-0" />
        {one}
      </span>
      <span className="data truncate">{asset.maps ? countOf(asset.maps, "map") : asset.formatLabel}</span>
      <span className="data hidden truncate text-right @3xl:block">{formatDetail(asset)}</span>
      <span className="data hidden truncate text-right @3xl:block">{formatSize(asset.size)}</span>
      <span className="data hidden truncate text-right text-ink-3 @5xl:block">{formatDay(asset.modified)}</span>
    </div>
  );
});
