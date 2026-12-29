import { Check, PencilSimple, Trash, X } from "@phosphor-icons/react";
import { useEffect, useState } from "react";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/controls";
import { Dialog } from "@/components/ui/dialog";
import { TagEditor } from "@/features/organize/tag-editor";
import { attempt, renewMarks, showTag } from "@/lib/actions";
import { api, type TagCount } from "@/lib/api";
import { countOf, formatCount } from "@/lib/format";
import { useBrowse, useRows } from "@/stores/browse";
import { useCollections } from "@/stores/collections";
import { close } from "./library-dialogs";

export function EditTags({ ids }: { ids: number[] }) {
  const name = useRows((now) => (ids.length === 1 ? now.rows.get(ids[0])?.name : undefined));
  return (
    <Dialog
      title={`Tags of ${name ?? countOf(ids.length, "asset")}`}
      about="Press Enter after each tag. Tags can be searched, and filtered by."
      onClose={close}
      // The list of offers may be longer than the dialog.
      className="[&>div]:overflow-visible"
      actions={<Button variant="primary" onClick={close}>Done</Button>}
    >
      <TagEditor ids={ids} focus />
    </Dialog>
  );
}

function TagRow({ tag, taken }: { tag: TagCount; taken: string[] }) {
  const [mode, setMode] = useState<"see" | "rename" | "delete">("see");
  const [name, setName] = useState(tag.name);
  const merges = name.trim().toLowerCase() !== tag.name.toLowerCase() && taken.includes(name.trim().toLowerCase());
  const back = () => {
    setMode("see");
    setName(tag.name);
  };
  const rename = async () => {
    if (name.trim() === tag.name) return back();
    if (await attempt(() => api.renameTag(tag.id, name))) {
      // A tag that went into another one is no filter any more.
      if (merges) dropFilter(tag.id);
      await renewMarks();
      setMode("see");
    }
  };
  if (mode === "rename") {
    return (
      <li className="py-0.5">
        <form className="flex items-center gap-1" onSubmit={(event) => { event.preventDefault(); void rename(); }}>
          <Input
            autoFocus
            data-escape
            aria-label={`New name for ${tag.name}`}
            value={name}
            maxLength={40}
            className="-ml-2.5 h-7 flex-1"
            onFocus={(event) => event.target.select()}
            onChange={(event) => setName(event.target.value)}
            onKeyDown={(event) => {
              if (event.key === "Escape") back();
            }}
          />
          <Button type="submit" size="sm" disabled={!name.trim()}><Check size={14} />{merges ? "Merge" : "Rename"}</Button>
          <Button variant="ghost" size="icon" aria-label="Cancel" onClick={back}><X size={14} /></Button>
        </form>
        {merges && <p className="py-1 text-ink-3">There is a tag {name.trim()} already. Both become one.</p>}
      </li>
    );
  }
  if (mode === "delete") {
    return (
      <li className="flex min-h-8 items-center gap-1">
        <span className="min-w-0 flex-1 truncate">Remove from {countOf(tag.count, "asset")}?</span>
        <Button
          size="sm"
          variant="danger"
          autoFocus
          onClick={async () => {
            if (!(await attempt(() => api.deleteTag(tag.id)))) return;
            dropFilter(tag.id);
            await renewMarks();
          }}
        >
          Delete {tag.name}
        </Button>
        <Button variant="ghost" size="icon" aria-label="Cancel" onClick={back}><X size={14} /></Button>
      </li>
    );
  }
  return (
    <li className="group flex min-h-8 items-center gap-1">
      <button type="button" title={`Show all with ${tag.name}`} onClick={() => { close(); showTag(tag.id); }} className="min-w-0 truncate rounded-sm font-medium hover:underline hover:underline-offset-3">
        {tag.name}
      </button>
      <span className="data ml-1.5 flex-1 text-xs text-ink-3">{formatCount(tag.count)}</span>
      <Button variant="ghost" size="icon" aria-label={`Rename ${tag.name}`} onClick={() => setMode("rename")}><PencilSimple size={15} /></Button>
      <Button variant="ghost" size="icon" aria-label={`Delete ${tag.name}`} onClick={() => setMode("delete")}><Trash size={15} /></Button>
    </li>
  );
}

function dropFilter(id: number) {
  const { filters, filter } = useBrowse.getState();
  if (filters.tags.includes(id)) filter({ tags: filters.tags.filter((tag) => tag !== id) });
}

export function ManageTags() {
  const [tags, setTags] = useState<TagCount[] | null>(null);
  const version = useCollections((now) => now.version);
  useEffect(() => void attempt(async () => setTags(await api.tags())), [version]);
  return (
    <Dialog title="Tags" about="Give two tags the same name to make them one." onClose={close} actions={<Button variant="primary" onClick={close}>Done</Button>}>
      <ul className="flex flex-col">
        {tags?.map((tag) => <TagRow key={`${tag.id} ${tag.name}`} tag={tag} taken={tags.filter((one) => one.id !== tag.id).map((one) => one.name.toLowerCase())} />)}
      </ul>
      {tags?.length === 0 && <p className="text-ink-3">There are no tags yet. Select assets and press T to add some.</p>}
    </Dialog>
  );
}
