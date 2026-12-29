import { CaretDown, DotsThree, LinkBreak } from "@phosphor-icons/react";
import { Button } from "@/components/ui/button";
import { Menu, MenuCheck, MenuItem, MenuLine, MenuSub } from "@/components/ui/menu";
import { attempt, forgetMapChoices, renewAll, splitMaterials } from "@/lib/actions";
import { api, pictureOfFile, type Details, type MapKind, type TextureMap } from "@/lib/api";
import { formatPixels, formatSize, lastPart } from "@/lib/format";
import { MAP_NAMES, PACKED_MAPS, SIMPLE_MAPS } from "@/lib/maps";
import { cn } from "@/lib/utils";
import { useDialogs } from "@/stores/dialogs";
import { Section } from "./parts";

function MapChoices({ asset, texture }: { asset: Details; texture: TextureMap }) {
  const choose = (map: MapKind | null) =>
    void attempt(async () => {
      await api.setMap(asset.id, texture.fileId, map);
      await renewAll();
    });
  const entry = (map: MapKind) => (
    <MenuCheck key={map} checked={texture.map === map} onSelect={() => choose(map)}>{MAP_NAMES[map]}</MenuCheck>
  );
  return (
    <>
      {SIMPLE_MAPS.map(entry)}
      <MenuSub label="Several in one picture">{PACKED_MAPS.map(entry)}</MenuSub>
      <MenuLine />
      <MenuItem onSelect={() => choose(null)}>Not part of this material</MenuItem>
    </>
  );
}

interface Props {
  asset: Details;
  /** The one that is shown large above. */
  shown: number | null;
  onShow: (fileId: number) => void;
}

/** What a material is made of, and the way to correct it. */
export function Maps({ asset, shown, onShow }: Props) {
  const byHand = asset.textures.some((texture) => texture.byHand);
  return (
    <Section
      title="Maps"
      end={
        <Menu
          align="end"
          trigger={<Button variant="ghost" size="icon" aria-label="More for this material" className="-my-1 -mr-1.5"><DotsThree size={18} weight="bold" /></Button>}
        >
          <MenuItem onSelect={() => useDialogs.getState().open({ name: "combine", ids: [asset.id], first: asset.name })}>Rename in the library…</MenuItem>
          <MenuItem onSelect={() => void splitMaterials([asset.id])}>Take apart into textures</MenuItem>
          {byHand && <MenuItem onSelect={() => void forgetMapChoices([asset.id])}>Go by the file names again</MenuItem>}
        </Menu>
      }
    >
      <ul className="-mx-1.5 flex flex-col">
        {asset.textures.map((texture) => (
          <li key={texture.fileId} className={cn("flex items-center gap-2.5 rounded-md p-1.5", shown === texture.fileId && "bg-active")}>
            <button
              type="button"
              disabled={texture.missing}
              aria-label={`Show ${MAP_NAMES[texture.map]}`}
              aria-pressed={shown === texture.fileId}
              onClick={() => onShow(texture.fileId)}
              className="size-10 shrink-0 overflow-hidden rounded-sm bg-mat"
            >
              {texture.missing ? (
                <LinkBreak size={18} className="m-auto text-warn" />
              ) : (
                <img src={pictureOfFile(texture, 320)} alt="" draggable={false} className="size-full object-cover" />
              )}
            </button>
            <div className="min-w-0 flex-1">
              <Menu
                trigger={
                  <button type="button" className="flex max-w-full items-center gap-1 rounded-sm font-medium hover:text-ink data-[state=open]:text-ink">
                    <span className="truncate">{MAP_NAMES[texture.map]}</span>
                    <CaretDown size={10} className="shrink-0 text-ink-3" />
                  </button>
                }
              >
                <MapChoices asset={asset} texture={texture} />
              </Menu>
              <p className="data flex justify-between gap-3 text-xs text-ink-3">
                <span title={texture.path} className={cn("truncate", texture.missing && "text-warn")}>
                  {texture.missing ? "Not found: " : ""}{lastPart(texture.path)}
                </span>
                <span className="shrink-0">{formatPixels(texture.width, texture.height) ?? formatSize(texture.size)}</span>
              </p>
            </div>
          </li>
        ))}
      </ul>
    </Section>
  );
}
