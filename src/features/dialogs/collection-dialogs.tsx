import { useState, type FormEvent } from "react";
import { Button } from "@/components/ui/button";
import { Dialog } from "@/components/ui/dialog";
import { addToCollection, renewMarks } from "@/lib/actions";
import { api, messageOf, type Collection } from "@/lib/api";
import { countOf } from "@/lib/format";
import { useBrowse } from "@/stores/browse";
import { useCollections, wayTo } from "@/stores/collections";
import { close, Confirm, NameField } from "./library-dialogs";

interface FormProps {
  title: string;
  about?: string;
  first: string;
  action: string;
  placeholder: string;
  save: (name: string) => Promise<unknown>;
}

function NameForm({ title, about, first, action, placeholder, save }: FormProps) {
  const [name, setName] = useState(first);
  const [error, setError] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  const submit = async (event: FormEvent) => {
    event.preventDefault();
    setBusy(true);
    try {
      await save(name);
      close();
    } catch (problem) {
      setError(messageOf(problem));
      setBusy(false);
    }
  };
  return (
    <Dialog
      title={title}
      about={about}
      onClose={close}
      actions={
        <>
          <Button onClick={close}>Cancel</Button>
          <Button variant="primary" type="submit" form="collection" disabled={busy || !name.trim()}>{action}</Button>
        </>
      }
    >
      <form id="collection" onSubmit={(event) => void submit(event)}>
        <NameField value={name} error={error} placeholder={placeholder} onChange={(name) => { setName(name); setError(null); }} />
      </form>
    </Dialog>
  );
}

export function NewCollection({ project, parent, assets }: { project: boolean; parent?: Collection; assets?: number[] }) {
  const with_ = assets?.length ? ` It starts with ${countOf(assets.length, "asset")}.` : "";
  return (
    <NameForm
      title={project ? "New project" : parent ? `New collection in ${parent.name}` : "New collection"}
      about={
        (project
          ? "A project holds the assets of something you make. It can have collections inside."
          : "A collection holds assets from anywhere. The files stay where they are.") + with_
      }
      first=""
      action={project ? "Create project" : "Create collection"}
      placeholder={project ? "Racing game" : "Rocks and cliffs"}
      save={async (name) => {
        const id = await api.createCollection(name, parent?.id ?? null, project);
        if (assets?.length) await addToCollection({ id, name: name.trim() }, assets);
        await useCollections.getState().load();
        // Somebody who only wants to put assets away stays where they are.
        if (!assets?.length) {
          useBrowse.getState().show("all");
          useBrowse.getState().enter({ collectionId: id });
        }
      }}
    />
  );
}

export function RenameCollection({ collection }: { collection: Collection }) {
  return (
    <NameForm
      title={collection.isProject ? "Rename project" : "Rename collection"}
      first={collection.name}
      action="Rename"
      placeholder=""
      save={async (name) => {
        await api.renameCollection(collection.id, name);
        await renewMarks();
      }}
    />
  );
}

export function RemoveCollection({ collection }: { collection: Collection }) {
  const all = useCollections((now) => now.collections) ?? [];
  const inside = all.filter((one) => one.id !== collection.id && wayTo(all, one.id).some((above) => above.id === collection.id));
  return (
    <Confirm
      title={`Remove “${collection.name}”?`}
      action={collection.isProject ? "Remove project" : "Remove collection"}
      doing="Removing…"
      onYes={async () => {
        await api.removeCollection(collection.id);
        const { scope, enter } = useBrowse.getState();
        const gone = [collection, ...inside].some((one) => one.id === scope.collectionId);
        if (gone) enter(collection.parentId === null ? {} : { collectionId: collection.parentId });
        await renewMarks();
      }}
    >
      {inside.length > 0 && `The ${countOf(inside.length, "collection")} inside will be removed, too. `}
      The assets stay in your libraries, and no file is touched.
    </Confirm>
  );
}
