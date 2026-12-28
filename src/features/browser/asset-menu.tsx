import { ArrowSquareOut, ArrowsOut, Copy, FolderOpen, Tag } from "@phosphor-icons/react";
import { MenuCheck, MenuItem, MenuLine, MenuSub, MenuTitle } from "@/components/ui/menu";
import { attempt, chooseKind, copyPaths } from "@/lib/actions";
import { api, KINDS, type Asset } from "@/lib/api";
import { countOf } from "@/lib/format";
import { colorOf, hasPicture, KIND_INFO } from "@/lib/kinds";
import { useBrowse, useRows } from "@/stores/browse";
import { useDialogs } from "@/stores/dialogs";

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

/** What can be done with the selected assets. */
export function AssetMenu() {
  const selected = useBrowse((now) => now.selected);
  const rows = useRows((now) => now.rows);
  const ids = [...selected];
  const assets = ids.map((id) => rows.get(id)).filter((asset) => asset !== undefined);
  const one = ids.length === 1 ? assets[0] : undefined;
  return (
    <>
      {ids.length > 1 && <MenuTitle>{countOf(ids.length, "asset")}</MenuTitle>}
      {one && (
        <>
          {hasPicture(one.format) && (
            <MenuItem icon={<ArrowsOut size={15} />} keys="Space" disabled={one.missing} onSelect={() => useDialogs.getState().open({ name: "look", id: one.id })}>
              View large
            </MenuItem>
          )}
          <MenuItem icon={<ArrowSquareOut size={15} />} disabled={one.missing} onSelect={() => void attempt(() => api.openFile(one.id))}>
            Open in its program
          </MenuItem>
          <MenuItem icon={<FolderOpen size={15} />} disabled={one.missing} onSelect={() => void attempt(() => api.showInFolder(one.id))}>
            Show in Explorer
          </MenuItem>
        </>
      )}
      <MenuItem icon={<Copy size={15} />} keys="Ctrl C" disabled={ids.length === 0} onSelect={() => void copyPaths(ids)}>
        {ids.length > 1 ? "Copy paths" : "Copy path"}
      </MenuItem>
      <MenuLine />
      <MenuSub icon={<Tag size={15} />} label="Category">
        <KindChoices assets={assets} ids={ids} />
      </MenuSub>
    </>
  );
}
