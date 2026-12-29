import { ArrowBendLeftUp, Briefcase, CardsThree, Export, PencilSimple, Plugs, Plus, Trash } from "@phosphor-icons/react";
import { useState } from "react";
import { Button } from "@/components/ui/button";
import { Menu, MenuItem, MenuLine, MenuSub } from "@/components/ui/menu";
import { Tooltip } from "@/components/ui/tooltip";
import { signOf } from "@/features/organize/collection-choices";
import { ProgramMark } from "@/features/programs/marks";
import { attempt, exportCollection, importInto } from "@/lib/actions";
import { api, type Collection } from "@/lib/api";
import { asTree, childrenOf, useCollections, wayTo } from "@/stores/collections";
import { useConnections } from "@/stores/connections";
import { useDialogs } from "@/stores/dialogs";
import { useLayout } from "@/stores/layout";
import { Row } from "./row";

function CollectionMenu({ collection }: { collection: Collection }) {
  const all = useCollections((now) => now.collections) ?? [];
  const connections = useConnections((now) => now.connections).filter((one) => one.collectionId === collection.id);
  const { open } = useDialogs.getState();
  // Not into itself, not into one that is inside of it, and not where it is.
  const targets = asTree(all).filter(
    ({ collection: other }) => other.id !== collection.parentId && !wayTo(all, other.id).some((one) => one.id === collection.id),
  );
  const moveTo = (parent: number | null) =>
    void attempt(async () => {
      await api.moveCollection(collection.id, parent);
      await useCollections.getState().load();
    });
  return (
    <>
      <MenuItem icon={<Plus size={15} />} onSelect={() => open({ name: "newCollection", project: false, parent: collection })}>New collection inside…</MenuItem>
      <MenuItem icon={<PencilSimple size={15} />} onSelect={() => open({ name: "renameCollection", collection })}>Rename…</MenuItem>
      {!collection.isProject && (targets.length > 0 || collection.parentId !== null) && (
        <MenuSub icon={<ArrowBendLeftUp size={15} />} label="Move into">
          {collection.parentId !== null && <MenuItem onSelect={() => moveTo(null)}>None, to the top</MenuItem>}
          {targets.map(({ collection: other, depth }) => {
            const Sign = signOf(other);
            return (
              <MenuItem key={other.id} icon={<Sign size={15} style={{ marginLeft: depth * 14 }} />} onSelect={() => moveTo(other.id)}>
                {other.name}
              </MenuItem>
            );
          })}
        </MenuSub>
      )}
      <MenuItem icon={<Export size={15} />} disabled={collection.assets === 0} onSelect={() => void exportCollection(collection)}>
        Copy to a folder…
      </MenuItem>
      {collection.isProject && (
        <>
          <MenuLine />
          {connections.map((connection) => (
            <MenuItem key={connection.id} icon={<ProgramMark id={connection.program} size={15} />} disabled={collection.assets === 0 || !connection.there} onSelect={() => void importInto(connection)}>
              Import into {connection.name}…
            </MenuItem>
          ))}
          <MenuItem icon={<Plugs size={15} />} onSelect={() => open({ name: "connect", collection })}>Connect a program…</MenuItem>
        </>
      )}
      <MenuLine />
      <MenuItem danger icon={<Trash size={15} />} onSelect={() => open({ name: "removeCollection", collection })}>
        Remove {collection.isProject ? "project" : "collection"}…
      </MenuItem>
    </>
  );
}

function CollectionRow({ collection, depth }: { collection: Collection; depth: number }) {
  const all = useCollections((now) => now.collections) ?? [];
  const [open, setOpen] = useState(true);
  const inside = childrenOf(all, collection.id);
  const Sign = signOf(collection);
  return (
    <>
      <Row
        scope={{ collectionId: collection.id }}
        label={collection.name}
        title={collection.name}
        icon={<Sign size={16} weight="duotone" />}
        depth={depth}
        count={collection.assets}
        open={inside.length > 0 ? open : undefined}
        onToggle={() => setOpen(!open)}
        drop={String(collection.id)}
        menu={<CollectionMenu collection={collection} />}
      />
      {open && inside.map((one) => <CollectionRow key={one.id} collection={one} depth={depth + 1} />)}
    </>
  );
}

export function CollectionList({ open }: { open: boolean }) {
  const all = useCollections((now) => now.collections);
  const { open: show } = useDialogs.getState();
  if (!all) return null;
  if (!open) {
    return (
      <div className="mt-3 -mr-1 border-t pt-3">
        <Tooltip side="right" text="Show collections">
          <Button variant="ghost" size="icon" aria-label="Show collections" onClick={useLayout.getState().toggleSidebar} className="w-full">
            <CardsThree size={16} weight="duotone" />
          </Button>
        </Tooltip>
      </div>
    );
  }
  return (
    <section aria-label="Collections" className="mt-4">
      <div className="flex h-7 items-center pl-2">
        <h2 className="flex-1 text-sm font-semibold text-ink">Collections</h2>
        <Menu
          align="end"
          trigger={
            <Button variant="ghost" size="icon" aria-label="New collection or project">
              <Plus size={15} />
            </Button>
          }
        >
          <MenuItem icon={<CardsThree size={15} />} onSelect={() => show({ name: "newCollection", project: false })}>New collection…</MenuItem>
          <MenuItem icon={<Briefcase size={15} />} onSelect={() => show({ name: "newCollection", project: true })}>New project…</MenuItem>
          <MenuItem icon={<Plugs size={15} />} onSelect={() => show({ name: "connect" })}>Project of another program…</MenuItem>
        </Menu>
      </div>
      <div className="mt-1 flex flex-col gap-px">
        {childrenOf(all, null).map((one) => <CollectionRow key={one.id} collection={one} depth={0} />)}
      </div>
      {all.length === 0 && <p className="px-2 pr-3 text-ink-3">Group assets from anywhere, for a project or a theme.</p>}
    </section>
  );
}
