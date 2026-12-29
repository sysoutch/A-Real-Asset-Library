import { Folder, FolderPlus, X } from "@phosphor-icons/react";
import { useEffect, useState, type FormEvent, type ReactNode } from "react";
import { toast } from "sonner";
import { Spinner } from "@/components/status";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/controls";
import { Dialog } from "@/components/ui/dialog";
import { addFolders, attempt, pickFolders, renewAll } from "@/lib/actions";
import { api, messageOf, type Library, type Problem, type Root } from "@/lib/api";
import { countOf, lastPart } from "@/lib/format";
import { useBrowse } from "@/stores/browse";
import { useDialogs } from "@/stores/dialogs";
import { useLibraries } from "@/stores/libraries";

export const close = () => useDialogs.getState().close();

export function NameField({ value, error, placeholder = "Environment kit", onChange }: { value: string; error: string | null; placeholder?: string; onChange: (name: string) => void }) {
  return (
    <div>
      <label htmlFor="name" className="mb-1.5 block font-medium">Name</label>
      <Input
        id="name"
        autoFocus
        value={value}
        maxLength={80}
        placeholder={placeholder}
        aria-invalid={error !== null}
        aria-describedby="name-error"
        onFocus={(event) => event.target.select()}
        onChange={(event) => onChange(event.target.value)}
      />
      <p id="name-error" role="alert" className="mt-1.5 min-h-[18px] text-danger">{error}</p>
    </div>
  );
}

export function NewLibrary({ folders: first = [] }: { folders?: string[] }) {
  const [name, setName] = useState(first[0] ? lastPart(first[0]) : "");
  const [folders, setFolders] = useState(first);
  const [error, setError] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);

  const choose = () =>
    attempt(async () => {
      const picked = await pickFolders("Choose folders with assets");
      if (picked.length === 0) return;
      setFolders((now) => [...new Set([...now, ...picked])]);
      setName((now) => now || lastPart(picked[0]));
    });

  const create = async (event: FormEvent) => {
    event.preventDefault();
    setBusy(true);
    try {
      const id = await api.createLibrary(name);
      await addFolders(id, folders);
      await useLibraries.getState().load();
      useBrowse.getState().enter({ libraryId: id });
      close();
    } catch (problem) {
      setError(messageOf(problem));
      setBusy(false);
    }
  };

  return (
    <Dialog
      title="New library"
      about="A library is a name for folders that belong together. The files stay where they are."
      onClose={close}
      actions={
        <>
          <Button onClick={close}>Cancel</Button>
          <Button variant="primary" type="submit" form="new-library" disabled={busy || !name.trim()}>Create library</Button>
        </>
      }
    >
      <form id="new-library" onSubmit={(event) => void create(event)}>
        <NameField value={name} error={error} onChange={(name) => { setName(name); setError(null); }} />
        <p className="mt-1 mb-1.5 font-medium">Folders</p>
        <ul className="flex flex-col gap-1">
          {folders.map((folder) => (
            <li key={folder} className="flex items-center gap-2 rounded-md bg-raised py-1 pr-1 pl-2.5">
              <Folder size={15} weight="duotone" className="shrink-0 text-ink-3" />
              <span title={folder} className="data min-w-0 flex-1 truncate">{folder}</span>
              <Button variant="ghost" size="icon" aria-label={`Leave out ${folder}`} onClick={() => setFolders(folders.filter((other) => other !== folder))}>
                <X size={13} />
              </Button>
            </li>
          ))}
        </ul>
        <Button className="mt-2" onClick={() => void choose()}>
          <FolderPlus size={16} />
          {folders.length > 0 ? "Add more folders" : "Choose folders"}
        </Button>
      </form>
    </Dialog>
  );
}

export function RenameLibrary({ library }: { library: Library }) {
  const [name, setName] = useState(library.name);
  const [error, setError] = useState<string | null>(null);
  const rename = async (event: FormEvent) => {
    event.preventDefault();
    try {
      await api.renameLibrary(library.id, name);
      await useLibraries.getState().load();
      useLibraries.getState().bump();
      close();
    } catch (problem) {
      setError(messageOf(problem));
    }
  };
  return (
    <Dialog
      title="Rename library"
      onClose={close}
      actions={
        <>
          <Button onClick={close}>Cancel</Button>
          <Button variant="primary" type="submit" form="rename-library" disabled={!name.trim()}>Rename</Button>
        </>
      }
    >
      <form id="rename-library" onSubmit={(event) => void rename(event)}>
        <NameField value={name} error={error} onChange={(name) => { setName(name); setError(null); }} />
      </form>
    </Dialog>
  );
}

/** What is done faster needs no word about it, which would only flash. */
const QUICK = 250;

interface Question {
  title: string;
  action: string;
  /** What to say while it is being done, such as "Removing…". */
  doing: string;
  children: ReactNode;
  onYes: () => Promise<unknown>;
}

export function Confirm({ title, action, doing, children, onYes }: Question) {
  const [busy, setBusy] = useState(false);
  const [slow, setSlow] = useState(false);
  useEffect(() => {
    if (!busy) return setSlow(false);
    const timer = setTimeout(() => setSlow(true), QUICK);
    return () => clearTimeout(timer);
  }, [busy]);
  return (
    <Dialog
      title={title}
      about={children}
      locked={busy}
      onClose={close}
      actions={
        <>
          <p role="status" className="mr-auto flex items-center gap-2 text-ink-2">{slow && <><Spinner />{doing}</>}</p>
          <Button autoFocus disabled={busy} onClick={close}>Cancel</Button>
          <Button
            variant="danger"
            disabled={busy}
            onClick={async () => {
              setBusy(true);
              if (await attempt(onYes)) close();
              else setBusy(false);
            }}
          >
            {action}
          </Button>
        </>
      }
    />
  );
}

/** Goes to a place that still exists after `gone` was removed. */
async function leave(gone: { libraryId?: number; rootId?: number }) {
  const { scope, enter } = useBrowse.getState();
  if (gone.rootId !== undefined && scope.rootId === gone.rootId) enter({ libraryId: scope.libraryId });
  else if (gone.libraryId !== undefined && scope.libraryId === gone.libraryId) enter({});
  await renewAll();
}

export function RemoveLibrary({ library }: { library: Library }) {
  return (
    <Confirm
      title={`Remove “${library.name}”?`}
      action="Remove library"
      doing="Removing…"
      onYes={async () => {
        await api.removeLibrary(library.id);
        await leave({ libraryId: library.id });
      }}
    >
      The app forgets this library with the tags, notes and categories that you gave its assets. No file on your disk is touched.
    </Confirm>
  );
}

export function RemoveFolder({ root }: { root: Root }) {
  return (
    <Confirm
      title={`Remove “${lastPart(root.path)}” from the library?`}
      action="Remove folder"
      doing="Removing…"
      onYes={async () => {
        await api.removeFolder(root.id);
        await leave({ rootId: root.id });
      }}
    >
      The app forgets {countOf(root.assets, "asset")} with their tags, notes and categories. The folder and its files stay on
      your disk.
    </Confirm>
  );
}

export function ForgetMissing({ root }: { root: Root }) {
  return (
    <Confirm
      title={`Forget ${countOf(root.missing, "missing asset")}?`}
      action="Forget them"
      doing="Forgetting…"
      onYes={async () => {
        const count = await api.forgetMissing(root.id);
        toast.success(`${countOf(count, "missing asset")} forgotten`);
        await renewAll();
      }}
    >
      Their files are not in {root.path} any more. If they come back later, they are new to the app, without their
      tags, notes and categories.
    </Confirm>
  );
}

export function Problems({ root }: { root: Root }) {
  const [problems, setProblems] = useState<Problem[] | null>(null);
  useEffect(() => void attempt(async () => setProblems(await api.scanProblems(root.id))), [root.id]);
  return (
    <Dialog
      title="Problems in the last scan"
      about={`In ${root.path}. Everything else was read as usual.`}
      className="w-[min(680px,calc(100vw-32px))]"
      onClose={close}
      actions={<Button variant="primary" onClick={close}>Done</Button>}
    >
      <ul className="flex flex-col">
        {problems?.map((problem, index) => (
          <li key={index} className="border-t py-2 select-text first:border-t-0">
            <p className="data font-medium break-all">{problem.path || "The folder itself"}</p>
            <p className="break-words text-ink-2">{problem.message.charAt(0).toUpperCase() + problem.message.slice(1)}</p>
          </li>
        ))}
      </ul>
      {problems && problems.length < root.problems && (
        <p className="border-t pt-2 text-ink-3">And {countOf(root.problems - problems.length, "more problem")}.</p>
      )}
    </Dialog>
  );
}
