import { Plus, X } from "@phosphor-icons/react";
import { Button } from "@/components/ui/button";
import { Menu } from "@/components/ui/menu";
import { takeOut } from "@/lib/actions";
import { api } from "@/lib/api";
import { cn } from "@/lib/utils";
import { InProjects } from "@/features/programs/in-projects";
import { useBrowse } from "@/stores/browse";
import { useCollections, wayTo } from "@/stores/collections";
import { CollectionChoices, signOf, useMarks } from "./collection-choices";
import { Note } from "./note";
import { TagEditor } from "./tag-editor";

function InCollections({ ids }: { ids: number[] }) {
  const all = useCollections((now) => now.collections) ?? [];
  const marks = useMarks(ids);
  return (
    <div className="flex flex-wrap gap-1">
      {marks?.collections.map(([id, count]) => {
        const way = wayTo(all, id);
        const own = way.at(-1);
        if (!own) return null;
        const Sign = signOf(own);
        return (
          <span key={id} className={cn("flex h-6 max-w-full items-center rounded-md bg-hover pl-1.5", count < ids.length && "text-ink-3")}>
            <Sign size={13} className="shrink-0 text-ink-3" />
            <button type="button" title={way.map((one) => one.name).join(" / ")} onClick={() => useBrowse.getState().enter({ collectionId: id })} className="ml-1.5 min-w-0 truncate rounded-sm hover:underline hover:underline-offset-3">
              {own.name}
            </button>
            {count < ids.length && <span className="data ml-1.5 shrink-0 text-xs">{count} of {ids.length}</span>}
            <button type="button" aria-label={`Remove from ${own.name}`} onClick={() => void takeOut(own, ids, false)} className="ml-0.5 flex size-6 shrink-0 items-center justify-center rounded-md text-ink-3 hover:text-ink">
              <X size={10} weight="bold" />
            </button>
          </span>
        );
      })}
      <Menu
        trigger={
          <Button variant="ghost" size="sm" aria-label="Add to a collection" className="h-6 px-1.5 text-ink-3">
            <Plus size={12} weight="bold" />
            {marks?.collections.length ? null : "Add to a collection"}
          </Button>
        }
      >
        <CollectionChoices ids={ids} />
      </Menu>
    </div>
  );
}

/** Everything that the user can add to assets. */
export function Organize({ ids }: { ids: number[] }) {
  const marks = useMarks(ids);
  const id = ids.length === 1 ? ids[0] : undefined;
  return (
    <section aria-label="Tags, collections and note" className="border-t px-4 pt-3 pb-4">
      <div className="grid grid-cols-[72px_minmax(0,1fr)] gap-x-4 gap-y-2.5 [&>h3]:leading-6 [&>h3]:text-ink-3">
        <h3>Tags</h3>
        <TagEditor ids={ids} />
        <h3>Collections</h3>
        <InCollections ids={ids} />
        <h3>Imported</h3>
        <InProjects ids={ids} />
        {id !== undefined && marks && (
          <>
            <h3 className="pt-0.5">Note</h3>
            <Note key={id} text={marks.note} label="Note" placeholder="Write a note" save={(text) => api.setNote(id, text)} />
          </>
        )}
      </div>
    </section>
  );
}
