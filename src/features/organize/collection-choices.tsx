import { Briefcase, CardsThree, Plus } from "@phosphor-icons/react";
import { useEffect, useState } from "react";
import { MenuCheck, MenuItem, MenuLine } from "@/components/ui/menu";
import { addToCollection, takeOut } from "@/lib/actions";
import { api, type Marks } from "@/lib/api";
import { asTree, useCollections } from "@/stores/collections";
import { useDialogs } from "@/stores/dialogs";

export const signOf = (collection: { isProject: boolean }) => (collection.isProject ? Briefcase : CardsThree);

const INDENT = 14;

/** What the user added to these assets, asked for again after each change. */
export function useMarks(ids: number[]): Marks | null {
  const [marks, setMarks] = useState<Marks | null>(null);
  const version = useCollections((now) => now.version);
  const key = ids.join();
  useEffect(() => {
    let current = true;
    void api.marks(ids).then((found) => current && setMarks(found), () => {});
    return () => void (current = false);
  }, [key, version]);
  return marks;
}

/** All projects and collections, with a check at those that the assets are in. */
export function CollectionChoices({ ids }: { ids: number[] }) {
  const all = useCollections((now) => now.collections) ?? [];
  const marks = useMarks(ids);
  const { open } = useDialogs.getState();
  return (
    <>
      {asTree(all).map(({ collection, depth }) => {
        const Sign = signOf(collection);
        const inside = marks?.collections.find(([id]) => id === collection.id)?.[1] ?? 0;
        const whole = inside === ids.length && inside > 0;
        return (
          <MenuCheck
            key={collection.id}
            checked={whole}
            stay
            icon={<Sign size={15} style={{ marginLeft: depth * INDENT }} />}
            end={inside > 0 && !whole ? `${inside} of ${ids.length}` : undefined}
            onSelect={() => void (whole ? takeOut(collection, ids, false) : addToCollection(collection, ids))}
          >
            {collection.name}
          </MenuCheck>
        );
      })}
      {all.length > 0 && <MenuLine />}
      <MenuItem icon={<Plus size={15} />} onSelect={() => open({ name: "newCollection", project: false, assets: ids })}>New collection…</MenuItem>
      <MenuItem icon={<Briefcase size={15} />} onSelect={() => open({ name: "newCollection", project: true, assets: ids })}>New project…</MenuItem>
    </>
  );
}
