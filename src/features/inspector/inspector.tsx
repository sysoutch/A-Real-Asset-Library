import { ArrowSquareOut, ArrowsOut, CaretDown, Copy, Cube, FolderOpen, LinkBreak, Star, Swatches } from "@phosphor-icons/react";
import { useEffect, useState } from "react";
import { Picture } from "@/components/picture";
import { Notice } from "@/components/status";
import { Strata } from "@/components/strata";
import { Button } from "@/components/ui/button";
import { Menu } from "@/components/ui/menu";
import { Tooltip } from "@/components/ui/tooltip";
import { canCombine, KindChoices } from "@/features/browser/asset-menu";
import { Resizer } from "@/features/shell/resizer";
import { attempt, copyPaths, relocate, toggleFavorites } from "@/lib/actions";
import { api, KINDS, type Asset, type AssetFile, type Details, type Kind } from "@/lib/api";
import { countOf, formatAgo, formatCount, formatPixels, formatSize, formatTime, lastPart } from "@/lib/format";
import { colorOf, KIND_INFO } from "@/lib/kinds";
import { commonName } from "@/lib/names";
import { clamp, cn } from "@/lib/utils";
import { useBrowse, useRows } from "@/stores/browse";
import { useDialogs } from "@/stores/dialogs";
import { INSPECTOR, isInspectorOpen, useLayout } from "@/stores/layout";
import { findRoot, useLibraries } from "@/stores/libraries";
import { Note } from "@/features/organize/note";
import { Connections } from "@/features/programs/connections";
import { OpenChoices, usePrograms } from "@/features/programs/open-choices";
import { Organize } from "@/features/organize/organize";
import { useCollections } from "@/stores/collections";
import { Maps } from "./maps";
import { Model } from "./model";
import { Fact, Facts, Section } from "./parts";
import { FILES } from "@/lib/platform";

function KindButton({ assets, ids }: { assets: Asset[]; ids: number[] }) {
  const first = assets[0]?.kind;
  const same = first && assets.length === ids.length && assets.every((asset) => asset.kind === first);
  const Sign = first && KIND_INFO[first].icon;
  return (
    <Menu
      trigger={
        <Button size="sm">
          {same && Sign ? <Sign size={15} weight="fill" style={{ color: colorOf(first) }} /> : null}
          {same ? KIND_INFO[first].one : "Set category"}
          <CaretDown size={10} />
        </Button>
      }
    >
      <KindChoices assets={assets} ids={ids} />
    </Menu>
  );
}

function FavoriteButton({ ids }: { ids: number[] }) {
  const on = useRows((now) => ids.every((id) => now.rows.get(id)?.favorite));
  return (
    <Tooltip text={on ? "Remove from favorites" : "Add to favorites"} keys="F">
      <Button variant="ghost" size="icon" aria-label="Favorite" aria-pressed={on} onClick={() => toggleFavorites(ids)} className="aria-pressed:bg-transparent">
        <Star size={16} weight={on ? "fill" : "regular"} />
      </Button>
    </Tooltip>
  );
}

const ROLES: Record<AssetFile["role"], string> = {
  main: "Main file",
  texture: "Texture",
  buffer: "Geometry and animation",
  material: "Materials",
  part: "Part",
};

const CONTENT: Partial<Record<AssetFile["content"], string>> = {
  empty: "This file is empty.",
  mismatch: "What is in this file does not fit its ending. Other programs may refuse it.",
  unreadable: "This file could not be read. Another program may have it open, or you may not be allowed to.",
  cloud: "This file is only in the cloud. Open it once to bring it to this computer.",
};

function Files({ asset }: { asset: Details }) {
  const total = asset.files.length + asset.lost.length;
  // Textures of a material are listed with what they are for.
  if (total < 2 || asset.textures.length > 0) return null;
  return (
    <Section title="Files" end={formatCount(asset.files.length)}>
      <ul className="flex flex-col gap-2">
        {asset.files.map((file) => (
          <li key={file.path} className="min-w-0">
            <p title={file.path} className="data truncate font-medium select-text">{file.path.split("/").pop()}</p>
            <p className="data flex justify-between gap-3 text-xs text-ink-3">
              <span className="truncate">{ROLES[file.role]}</span>
              <span className="shrink-0">{formatPixels(file.width, file.height) ?? formatSize(file.size)}</span>
            </p>
          </li>
        ))}
        {asset.lost.map((path) => (
          <li key={path} className="flex min-w-0 gap-2">
            <div className="min-w-0 flex-1">
              <p title={path} className="data truncate font-medium text-ink-2 select-text">{path.split("/").pop()}</p>
              <p title={path} className="data truncate text-xs text-warn">Not found in {path.split("/").slice(0, -1).join("/") || "the same folder"}</p>
            </div>
            <LinkBreak size={14} className="mt-0.5 shrink-0 text-warn" />
          </li>
        ))}
      </ul>
    </Section>
  );
}

function Copies({ asset }: { asset: Details }) {
  if (asset.copies.length === 0) return null;
  return (
    <Section title="Identical files" end={formatCount(asset.copies.length)}>
      <ul className="-mx-1.5 flex flex-col">
        {asset.copies.map((copy) => (
          <li key={copy.id} className="flex items-center gap-1">
            <button type="button" title={copy.fullPath} onClick={() => useBrowse.getState().reveal(copy.id)} className="min-w-0 flex-1 rounded-md px-1.5 py-1 text-left hover:bg-hover">
              <span className="data block truncate font-medium">{lastPart(copy.fullPath)}</span>
              <span className="data block truncate text-xs text-ink-3 [direction:rtl]"><bdi>{copy.fullPath.slice(0, -lastPart(copy.fullPath).length - 1)}</bdi></span>
            </button>
            <Tooltip text={`Show in ${FILES}`}>
              <Button variant="ghost" size="icon" aria-label={`Show ${copy.name} in ${FILES}`} onClick={() => void attempt(() => api.showInFolder(copy.id))}>
                <FolderOpen size={16} />
              </Button>
            </Tooltip>
          </li>
        ))}
      </ul>
    </Section>
  );
}

/** What copies cost, for the view that shows them. */
function Spare() {
  const ids = useBrowse((now) => now.ids);
  const [spare, setSpare] = useState<[number, number] | null>(null);
  useEffect(() => {
    let current = true;
    void api.spareCopies(ids ?? []).then((found) => current && setSpare(found), () => {});
    return () => void (current = false);
  }, [ids]);
  if (!spare || spare[0] === 0) return null;
  return (
    <div className="px-4 pb-4">
      <p className="data text-xl font-semibold">{formatSize(spare[1])}</p>
      <p className="text-ink-2">
        in {countOf(spare[0], "file")} that {spare[0] === 1 ? "is a copy" : "are copies"} of others. The app does not delete files. Use{" "}
        {`“Show in ${FILES}”`} to look at them, and check first that no project needs them.
      </p>
    </div>
  );
}

function One({ id }: { id: number }) {
  const [asset, setAsset] = useState<Details | null>(null);
  const [gone, setGone] = useState(false);
  const [failed, setFailed] = useState(false);
  /** The texture of a material that is shown instead of the main one. */
  const [chosen, setChosen] = useState<number | null>(null);
  useEffect(() => setChosen(null), [id]);
  const version = useLibraries((now) => now.version);
  const root = useLibraries((now) => findRoot(now.libraries, asset?.rootId));
  const programs = usePrograms(asset ?? undefined);
  useEffect(() => {
    let current = true;
    api.assetDetails(id).then(
      (details) => {
        if (!current) return;
        setAsset(details);
        setFailed(false);
        setGone(false);
      },
      () => current && setGone(true),
    );
    return () => void (current = false);
  }, [id, version]);

  if (gone) return <p className="p-4 text-ink-3">This asset is not in the library any more.</p>;
  // The one before stays until the new one is there, so nothing flickers.
  if (!asset) return null;
  const picture = asset.picture && !asset.missing;
  const texture = asset.textures.find((texture) => texture.fileId === chosen && !texture.missing);
  const { width, height } = texture ?? asset;
  const trouble = CONTENT[asset.files[0]?.content];
  const look = () => useDialogs.getState().open({ name: "look", id: asset.id });
  return (
    <>
      <div className="group relative">
        <button
          type="button"
          disabled={!picture}
          aria-label={asset.solid ? "View in 3D" : "View large"}
          onClick={look}
          style={{ aspectRatio: width && height && !failed ? clamp(width / height, 1, 2.4) : 1.6 }}
          className="block max-h-[42vh] w-full overflow-hidden bg-mat -outline-offset-2"
        >
          <Picture key={`${asset.id} ${texture?.fileId}`} asset={asset} texture={texture} side={1280} icon={88} onFail={() => setFailed(true)} />
        </button>
        {picture && (
          <span aria-hidden className="pointer-events-none absolute right-3 bottom-3 flex size-7 items-center justify-center rounded-md bg-black/55 text-white opacity-0 transition-opacity group-hover:opacity-100">
            {asset.solid ? <Cube size={15} /> : <ArrowsOut size={15} />}
          </span>
        )}
      </div>
      <div className="px-4 pt-3 pb-4">
        <h2 className="text-base font-semibold break-words select-text">{asset.name}</h2>
        <div className="mt-3 flex items-center gap-1">
          <KindButton assets={[asset]} ids={[asset.id]} />
          <div className="flex-1" />
          <FavoriteButton ids={[asset.id]} />
          <Tooltip text={`Show in ${FILES}`}>
            <Button variant="ghost" size="icon" aria-label={`Show in ${FILES}`} disabled={asset.missing} onClick={() => void attempt(() => api.showInFolder(asset.id))}>
              <FolderOpen size={16} />
            </Button>
          </Tooltip>
          {programs.length > 0 && !asset.missing ? (
            <Menu
              align="end"
              trigger={
                <Button variant="ghost" size="icon" aria-label="Open in a program" title="Open in a program">
                  <ArrowSquareOut size={16} />
                </Button>
              }
            >
              <OpenChoices asset={asset} />
            </Menu>
          ) : (
            <Tooltip text="Open in its program">
              <Button variant="ghost" size="icon" aria-label="Open in its program" disabled={asset.missing} onClick={() => void attempt(() => api.openFile(asset.id))}>
                <ArrowSquareOut size={16} />
              </Button>
            </Tooltip>
          )}
          <Tooltip text="Copy path">
            <Button variant="ghost" size="icon" aria-label="Copy path" onClick={() => void copyPaths([asset.id])}>
              <Copy size={16} />
            </Button>
          </Tooltip>
        </div>
        <div className="mt-3 flex flex-col gap-2 empty:hidden">
          {root?.state === "offline" && (
            <Notice tone="warn" action={<Button size="sm" onClick={() => void relocate(root.id)}>Choose the folder…</Button>}>
              The folder {root.path} cannot be reached. Connect its disk, or choose where it is now.
            </Notice>
          )}
          {asset.missing && (
            <Notice tone="danger">
              This file is gone from its folder. If it comes back, the app finds it again. To take it off the list, choose
              “Forget missing assets” in the menu of its folder.
            </Notice>
          )}
          {!asset.missing && trouble && <Notice tone="warn">{trouble}</Notice>}
          {!asset.missing && !trouble && failed && (
            <Notice tone="warn">{asset.solid ? "The viewer could not open this file. It may be damaged, or packed in a way that the app does not know." : "No picture could be made of this file. It may be damaged."}</Notice>
          )}
          {!asset.missing && asset.lost.length > 0 && (
            <Notice tone="warn">
              {asset.lost.length === 1 ? "A file that this asset needs is" : `${asset.lost.length} files that this asset needs are`} missing. It may show up without some textures.
            </Notice>
          )}
        </div>
      </div>
      <Organize ids={[asset.id]} />
      {asset.textures.length > 0 && <Maps asset={asset} shown={texture?.fileId ?? null} onShow={setChosen} />}
      {asset.model && <Model model={asset.model} />}
      <Copies asset={asset} />
      <Section title="About">
        <Facts>
          <Fact label="Format">{asset.textures.length > 0 ? [...new Set(asset.textures.map((one) => one.path.split(".").pop()?.toUpperCase()))].join(", ") : asset.formatLabel}</Fact>
          <Fact label="Resolution">{formatPixels(asset.width, asset.height)}</Fact>
          <Fact label="Size">{formatSize(asset.size)}</Fact>
          <Fact label="Changed">{formatTime(asset.modified)}</Fact>
          <Fact label="Added">{formatTime(asset.addedAt)}</Fact>
          <Fact label="Library">{asset.library}</Fact>
          <Fact label="Place">{asset.fullPath}</Fact>
        </Facts>
      </Section>
      <Files asset={asset} />
    </>
  );
}

function Several({ ids }: { ids: number[] }) {
  const rows = useRows((now) => now.rows);
  useEffect(() => useRows.getState().want(ids.slice(0, 2000)), [ids]);
  const assets = ids.map((id) => rows.get(id)).filter((asset) => asset !== undefined);
  const complete = assets.length === ids.length;
  const kinds: Partial<Record<Kind, number>> = {};
  for (const asset of assets) kinds[asset.kind] = (kinds[asset.kind] ?? 0) + 1;
  return (
    <>
      <div className="grid grid-cols-3 gap-1 p-4 pb-0">
        {assets.slice(0, 9).map((asset) => (
          <div key={asset.id} title={asset.name} className="aspect-square overflow-hidden rounded-sm bg-mat">
            <Picture asset={asset} side={320} icon={28} />
          </div>
        ))}
      </div>
      <div className="px-4 pt-3 pb-4">
        <h2 className="text-base font-semibold">{countOf(ids.length, "asset")} selected</h2>
        <div className="mt-3 flex items-center gap-2">
          <KindButton assets={assets} ids={ids} />
          <Button size="sm" variant="ghost" onClick={() => void copyPaths(ids)}>
            <Copy size={15} />
            Copy paths
          </Button>
          <div className="flex-1" />
          <FavoriteButton ids={ids} />
        </div>
        <div className="mt-2 empty:hidden">
          {canCombine(assets, ids) && (
            <Button size="sm" onClick={() => useDialogs.getState().open({ name: "combine", ids, first: assets.find((asset) => asset.maps > 0)?.name ?? commonName(assets.map((asset) => asset.name)) })}>
              <Swatches size={15} />
              Combine into a material…
            </Button>
          )}
        </div>
      </div>
      <Organize ids={ids} />
      {complete && (
        <Section title="Categories" end={formatSize(assets.reduce((all, asset) => all + asset.size, 0))}>
          <Layers kinds={kinds} />
        </Section>
      )}
    </>
  );
}

function Layers({ kinds, onChoose }: { kinds: Partial<Record<Kind, number>>; onChoose?: (kind: Kind) => void }) {
  return (
    <>
      <Strata kinds={kinds} className="h-6" />
      <ul className="mt-3 flex flex-col">
        {KINDS.filter((kind) => kinds[kind]).map((kind) => {
          const row = (
            <>
              <span style={{ background: colorOf(kind) }} className="size-2.5 rounded-[2px]" />
              <span className="flex-1 text-left">{KIND_INFO[kind].many}</span>
              <span className="data text-ink-2">{formatCount(kinds[kind]!)}</span>
            </>
          );
          const style = "flex h-7 w-full items-center gap-2.5";
          return (
            <li key={kind}>
              {onChoose ? (
                <button type="button" onClick={() => onChoose(kind)} className={cn(style, "-mx-2 w-[calc(100%+16px)] rounded-md px-2 hover:bg-hover")}>
                  {row}
                </button>
              ) : (
                <div className={style}>{row}</div>
              )}
            </li>
          );
        })}
      </ul>
    </>
  );
}

/** Nothing is selected, so it is about the place that is open. */
function Overview() {
  const libraries = useLibraries((now) => now.libraries);
  const scope = useBrowse((now) => now.scope);
  const counts = useBrowse((now) => now.counts);
  const view = useBrowse((now) => now.view);
  const collection = useCollections((now) => now.collections?.find((one) => one.id === scope.collectionId));
  const library = libraries?.find((library) => library.id === scope.libraryId);
  const root = findRoot(libraries, scope.rootId);
  if (!libraries || libraries.length === 0 || !counts) return null;
  const roots = root ? [root] : (library ? [library] : libraries).flatMap((library) => library.roots);
  const title = collection?.name ?? scope.folder?.split("/").pop() ?? root?.path ?? library?.name ?? "All libraries";
  const last = Math.max(0, ...roots.map((root) => root.scannedAt ?? 0));
  const offline = roots.filter((root) => root.state === "offline");
  return (
    <>
      <div className="px-4 pt-4 pb-4">
        <h2 className="text-base font-semibold break-words">{title}</h2>
        <p className="text-ink-3">{collection && (collection.isProject ? "Project with " : "Collection with ")}{countOf(counts.all, "asset")}</p>
        {collection && (
          <div className="mt-3">
            <Note
              key={collection.id}
              text={collection.note}
              label={`Note about ${collection.name}`}
              placeholder="What is it for?"
              save={async (text) => {
                await api.setCollectionNote(collection.id, text);
                await useCollections.getState().load();
              }}
            />
          </div>
        )}
        {counts.all > 0 && (
          <div className="mt-4">
            <Layers kinds={counts.kinds} onChoose={(kind) => useBrowse.getState().show(kind)} />
          </div>
        )}
      </div>
      {collection?.isProject && <Connections collection={collection} />}
      {view === "copies" && <Spare />}
      {!collection && offline.length > 0 && (
        <div className="flex flex-col gap-2 px-4 pb-4">
          {offline.map((root) => (
            <Notice key={root.id} tone="warn" action={<Button size="sm" onClick={() => void relocate(root.id)}>Choose the folder…</Button>}>
              The folder {root.path} cannot be reached. Connect its disk, or choose where it is now.
            </Notice>
          ))}
        </div>
      )}
      {!collection && <Section title="Folders" end={last > 0 ? `Scanned ${formatAgo(last)}` : undefined}>
        <ul className="flex flex-col gap-1.5">
          {roots.map((root) => (
            <li key={root.id} className="flex items-baseline justify-between gap-3">
              <span className="data min-w-0 break-words text-ink-2 select-text">{root.path}</span>
              <span className="data shrink-0 text-ink-3">{formatCount(root.assets)}</span>
            </li>
          ))}
        </ul>
        {roots.length === 0 && <p className="text-ink-3">This library has no folders yet.</p>}
      </Section>}
    </>
  );
}

export function Inspector() {
  const open = useLayout(isInspectorOpen);
  const width = useLayout((now) => now.inspectorWidth);
  const selected = useBrowse((now) => now.selected);
  const empty = useLibraries((now) => !now.libraries?.length);
  // Before there is a library, there is nothing to tell.
  if (!open || empty) return null;
  const ids = [...selected];
  return (
    <aside aria-label="Details" style={{ width }} className="relative shrink-0 bg-panel">
      <div className="h-full overflow-x-hidden overflow-y-auto">
        {ids.length === 0 && <Overview />}
        {ids.length === 1 && <One id={ids[0]} />}
        {ids.length > 1 && <Several ids={ids} />}
      </div>
      <Resizer side="left" label="Width of the details" width={width} {...INSPECTOR} onChange={(inspectorWidth) => useLayout.getState().set({ inspectorWidth })} />
    </aside>
  );
}
