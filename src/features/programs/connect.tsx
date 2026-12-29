import { Check, FolderOpen } from "@phosphor-icons/react";
import { useEffect, useState } from "react";
import { open } from "@tauri-apps/plugin-dialog";
import { toast } from "sonner";
import { Notice, Spinner } from "@/components/status";
import { Button } from "@/components/ui/button";
import { Dialog } from "@/components/ui/dialog";
import { close, Confirm } from "@/features/dialogs/library-dialogs";
import { importInto, renewConnections } from "@/lib/actions";
import { api, messageOf, type Collection, type Connection, type Program, type RecentProject } from "@/lib/api";
import { cn } from "@/lib/utils";
import { useBrowse } from "@/stores/browse";
import { ProgramMark } from "./marks";

/** Connects a project of another program with one in the app. */
export function Connect({ collection, ids }: { collection?: Collection; ids?: number[] }) {
  const [programs, setPrograms] = useState<Program[] | null>(null);
  const [chosen, setChosen] = useState<Program | null>(null);
  const [recent, setRecent] = useState<RecentProject[] | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);

  useEffect(() => {
    void api.programs().then((all) => {
      // The others only open files, and have no projects here.
      const found = all.filter((program) => program.project !== null);
      setPrograms(found);
      setChosen(found.find((program) => program.chosen) ?? found[0]);
    }, (problem) => setError(messageOf(problem)));
  }, []);
  useEffect(() => {
    if (!chosen) return;
    let current = true;
    setRecent(null);
    void api.recentProjects(chosen.id).then((found) => current && setRecent(found), () => current && setRecent([]));
    return () => void (current = false);
  }, [chosen]);

  const connect = async (path: string) => {
    if (!chosen) return;
    setError(null);
    setBusy(true);
    try {
      const connection = await api.connectProject(chosen.id, path, collection?.id ?? null);
      close();
      await renewConnections();
      toast.success(`${connection.name} is connected`);
      if (ids?.length) return void importInto(connection, ids);
      useBrowse.getState().show("all");
      useBrowse.getState().enter({ collectionId: connection.collectionId });
    } catch (problem) {
      setError(messageOf(problem));
      setBusy(false);
    }
  };
  const choose = async () => {
    const path = await open({ directory: true, title: `Choose a project of ${chosen?.name}` }).catch(() => null);
    if (path) await connect(path);
  };
  return (
    <Dialog
      title="Connect a project"
      about={
        collection
          ? `Assets of ${collection.name} can then be imported into it. Connecting changes nothing in it.`
          : "The app makes a project with the same name for its assets. Connecting changes nothing in it."
      }
      className="w-[min(640px,calc(100vw-32px))]"
      onClose={close}
    >
      <div className="flex flex-col gap-4 pb-2">
        {programs && programs.length > 1 && (
          <div role="radiogroup" aria-label="Program" className="grid grid-cols-2 gap-1.5 sm:grid-cols-4">
            {programs.map((program) => (
              <button
                key={program.id}
                type="button"
                role="radio"
                aria-checked={chosen?.id === program.id}
                onClick={() => { setChosen(program); setError(null); }}
                className={cn(
                  "flex h-14 items-center gap-2.5 rounded-md bg-raised px-3 text-left shadow-[inset_0_0_0_1px_var(--line)] hover:bg-hover",
                  chosen?.id === program.id && "bg-active shadow-[inset_0_0_0_1px_var(--ink-3)]",
                )}
              >
                <ProgramMark id={program.id} size={20} />
                <span className="min-w-0">
                  <span className="block truncate font-medium">{program.name}</span>
                  <span className="data block truncate text-xs text-ink-3">{versionOf(program)}</span>
                </span>
              </button>
            ))}
          </div>
        )}
        {error && <Notice tone="danger">{error}</Notice>}
        {chosen && (
          <section aria-label="Projects">
            <div className="mb-1.5 flex items-center justify-between gap-3">
              <div>
                <h3 className="font-medium">Used lately</h3>
              </div>
              <Button size="sm" disabled={busy} onClick={() => void choose()}>
                <FolderOpen size={15} />
                Choose a folder…
              </Button>
            </div>
            <div className="-mx-2 h-[min(320px,44vh)] overflow-y-auto">
              {!recent && <div className="p-2"><Spinner /></div>}
              {recent?.length === 0 && (
                <p className="p-2 text-ink-3">
                  Nothing was found that {chosen.name} worked on lately. {chosen.project}.
                </p>
              )}
              <ul>
                {recent?.map((project) => (
                  <li key={project.path}>
                    <button
                      type="button"
                      disabled={busy || project.connected}
                      onClick={() => void connect(project.path)}
                      className="flex w-full items-center gap-3 rounded-md px-2 py-1.5 text-left hover:bg-hover disabled:pointer-events-none"
                    >
                      <span className={cn("min-w-0 flex-1", project.connected && "opacity-55")}>
                        <span className="block truncate font-medium">{project.name}</span>
                        <span title={project.path} className="data block truncate text-xs text-ink-3">{project.path}</span>
                      </span>
                      {project.connected && <span className="flex shrink-0 items-center gap-1 text-xs text-ink-3"><Check size={12} weight="bold" />Connected</span>}
                    </button>
                  </li>
                ))}
              </ul>
            </div>
          </section>
        )}
      </div>
    </Dialog>
  );
}

export function versionOf(program: Program): string {
  return program.chosen ? program.chosen.version || "Installed" : "Not found";
}

export function Disconnect({ connection }: { connection: Connection }) {
  return (
    <Confirm
      title={`Disconnect “${connection.name}”?`}
      action="Disconnect"
      doing="Disconnecting…"
      onYes={async () => {
        await api.disconnectProject(connection.id);
        await renewConnections();
      }}
    >
      The files that were imported stay in {connection.programName}. This app only forgets what it imported, and will not notice changes any more.
    </Confirm>
  );
}
