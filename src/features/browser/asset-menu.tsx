import { ArrowSquareIn, ArrowSquareOut, ArrowsOut, CardsThree, Copy, Export, FolderMinus, FolderOpen, Shapes, Star, Swatches, Tag } from "@phosphor-icons/react";
import { MenuCheck, MenuItem, MenuLine, MenuSub, MenuTitle } from "@/components/ui/menu";
import { attempt, chooseKind, copyPaths, splitMaterials, takeOut, toggleFavorites } from "@/lib/actions";
import { api, KINDS, type Asset } from "@/lib/api";
import { countOf } from "@/lib/format";
import { colorOf, KIND_INFO } from "@/lib/kinds";
import { commonName } from "@/lib/names";
import { CollectionChoices } from "@/features/organize/collection-choices";
import { OpenChoices, usePrograms } from "@/features/programs/open-choices";
import { ProjectChoices } from "@/features/programs/project-choices";
import { useBrowse, useRows } from "@/stores/browse";
import { useCollections } from "@/stores/collections";
import { useDialogs } from "@/stores/dialogs";
import { FILES } from "@/lib/platform";

/** The categories, to correct one. */
export function KindChoices({ assets, ids }: { assets: Asset[]; ids: number[] }) {
  const first = assets[0]?.kind;
  const same = assets.length === ids.length && assets.every((asset) => asset.kind === first);
  const corrected = assets.some((asset) => asset.foundKind);
  return (
    <>
      {KINDS.map((kind) => {
        const { one, icon: Sign } = KIND_INFO[kind];
        return (
          <MenuCheck
            key={kind}
            checked={same && first === kind}
            icon={<Sign size={15} style={{ color: colorOf(kind) }} />}
            onSelect={() => void chooseKind(ids, kind)}
          >
            {one}
          </MenuCheck>
        );
      })}
      {corrected && (
        <>
          <MenuLine />
          <MenuItem onSelect={() => void chooseKind(ids, null)}>Use the category that was found</MenuItem>
        </>
      )}
    </>
  );
}

/** More are most likely not the maps of one material. */
const MOST_MAPS = 24;

/** Whether these could be the maps of one material. */
export function canCombine(assets: Asset[], ids: number[]) {
  const fits = (asset: Asset) =>
    asset.rootId === assets[0].rootId && (asset.maps > 0 || ["texture", "decal", "reference", "hdri"].includes(asset.kind));
  return ids.length > 1 && ids.length <= MOST_MAPS && assets.length === ids.length && assets.every(fits);
}

/** What can be done with the selected assets. */
export function AssetMenu() {
  const selected = useBrowse((now) => now.selected);
  const rows = useRows((now) => now.rows);
  const ids = [...selected];
  const assets = ids.map((id) => rows.get(id)).filter((asset) => asset !== undefined);
  const one = ids.length === 1 ? assets[0] : undefined;
  const programs = usePrograms(one);
  const here = useCollections((now) => now.collections);
  const scope = useBrowse((now) => now.scope);
  const collection = here?.find((one) => one.id === scope.collectionId);
  const starred = assets.length > 0 && assets.every((asset) => asset.favorite);
  const { open } = useDialogs.getState();
  const materials = assets.filter((asset) => asset.maps > 0);
  return (
    <>
      {ids.length > 1 && <MenuTitle>{countOf(ids.length, "asset")}</MenuTitle>}
      {one && (
        <>
          {one.picture && (
            <MenuItem icon={<ArrowsOut size={15} />} keys="Space" disabled={one.missing} onSelect={() => useDialogs.getState().open({ name: "look", id: one.id })}>
              {one.solid ? "View in 3D" : "View large"}
            </MenuItem>
          )}
          {programs.length > 0 && !one.missing ? (
            <MenuSub icon={<ArrowSquareOut size={15} />} label="Open in">
              <OpenChoices asset={one} />
            </MenuSub>
          ) : (
            <MenuItem icon={<ArrowSquareOut size={15} />} disabled={one.missing} onSelect={() => void attempt(() => api.openFile(one.id))}>
              Open in its program
            </MenuItem>
          )}
          <MenuItem icon={<FolderOpen size={15} />} disabled={one.missing} onSelect={() => void attempt(() => api.showInFolder(one.id))}>
            Show in {FILES}
          </MenuItem>
        </>
      )}
      <MenuItem icon={<Copy size={15} />} keys="Ctrl C" disabled={ids.length === 0} onSelect={() => void copyPaths(ids)}>
        {ids.length > 1 ? "Copy paths" : "Copy path"}
      </MenuItem>
      <MenuLine />
      <MenuItem icon={<Star size={15} weight={starred ? "fill" : "regular"} />} keys="F" disabled={ids.length === 0} onSelect={() => toggleFavorites(ids)}>
        {starred ? "Remove from favorites" : "Add to favorites"}
      </MenuItem>
      <MenuItem icon={<Tag size={15} />} keys="T" disabled={ids.length === 0} onSelect={() => open({ name: "tags", ids })}>Tags…</MenuItem>
      <MenuSub icon={<CardsThree size={15} />} label="Collections">
        <CollectionChoices ids={ids} />
      </MenuSub>
      {collection && (
        <MenuItem icon={<FolderMinus size={15} />} onSelect={() => void takeOut(collection, ids, true)}>Remove from {collection.name}</MenuItem>
      )}
      <MenuItem icon={<Export size={15} />} disabled={ids.length === 0} onSelect={() => open({ name: "export", ids, first: one?.name ?? "Assets" })}>
        Copy to a folder…
      </MenuItem>
      <MenuSub icon={<ArrowSquareIn size={15} />} label="Import into">
        <ProjectChoices ids={ids} />
      </MenuSub>
      <MenuLine />
      <MenuSub icon={<Shapes size={15} />} label="Category">
        <KindChoices assets={assets} ids={ids} />
      </MenuSub>
      {canCombine(assets, ids) && (
        <MenuItem
          icon={<Swatches size={15} />}
          onSelect={() => useDialogs.getState().open({ name: "combine", ids, first: materials[0]?.name ?? commonName(assets.map((asset) => asset.name)) })}
        >
          Combine into a material…
        </MenuItem>
      )}
      {materials.length === ids.length && ids.length > 0 && (
        <MenuItem icon={<Swatches size={15} />} onSelect={() => void splitMaterials(ids)}>Take apart into textures</MenuItem>
      )}
    </>
  );
}
