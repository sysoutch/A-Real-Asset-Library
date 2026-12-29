import { Folder } from "@phosphor-icons/react";
import { useEffect, useState, type FormEvent } from "react";
import { open } from "@tauri-apps/plugin-dialog";
import { Notice } from "@/components/status";
import { Button } from "@/components/ui/button";
import { Dialog } from "@/components/ui/dialog";
import { attempt } from "@/lib/actions";
import { api, messageOf, type Exported } from "@/lib/api";
import { countOf, formatSize } from "@/lib/format";
import { close, NameField } from "./library-dialogs";
import { FILES } from "@/lib/platform";

/** The next export most likely goes to the same place. */
let lastTarget = "";

/** Copies assets, with every file they need, into a new folder. */
export function Export({ ids, first }: { ids: number[]; first: string }) {
  const [name, setName] = useState(first);
  const [target, setTarget] = useState(lastTarget);
  const [size, setSize] = useState<{ files: number; bytes: number; missing: number } | null>(null);
  const [progress, setProgress] = useState<[number, number] | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [done, setDone] = useState<Exported | null>(null);
  useEffect(() => void attempt(async () => setSize(await api.exportSize(ids))), [ids]);

  const choose = () =>
    attempt(async () => {
      const path = await open({ directory: true, title: "Where should the copy go?" });
      if (path) setTarget(path);
    });
  const run = async (event: FormEvent) => {
    event.preventDefault();
    setError(null);
    lastTarget = target;
    setProgress([0, 1]);
    try {
      setDone(await api.exportAssets(ids, target, name, (done, total) => setProgress([done, total])));
    } catch (problem) {
      setError(messageOf(problem));
    }
    setProgress(null);
  };

  if (done) {
    return (
      <Dialog
        title={`${countOf(done.files, "file")} copied`}
        about={done.folder}
        onClose={close}
        actions={
          <>
            <Button onClick={() => void attempt(() => api.showPath(done.folder))}>Show in {FILES}</Button>
            <Button variant="primary" onClick={close}>Done</Button>
          </>
        }
      >
        {done.missing.length > 0 && <Notice tone="warn">{countOf(done.missing.length, "file")} could not be copied, because {done.missing.length === 1 ? "it is" : "they are"} missing.</Notice>}
      </Dialog>
    );
  }
  const busy = progress !== null;
  const stop = () => void api.stopExport();
  const part = progress ? progress[0] / Math.max(progress[1], 1) : 0;
  return (
    <Dialog
      title={`Copy ${countOf(ids.length, "asset")} to a folder`}
      about="The app makes a new folder and copies the assets into it, with all files that belong to them. The originals stay as they are."
      onClose={() => { if (busy) stop(); else close(); }}
      actions={
        busy ? (
          <Button onClick={stop}>Stop</Button>
        ) : (
          <>
            <Button onClick={close}>Cancel</Button>
            <Button variant="primary" type="submit" form="export" disabled={!name.trim() || !target || !size?.files}>Copy files</Button>
          </>
        )
      }
    >
      {busy ? (
        <div className="pb-2">
          <div role="progressbar" aria-label="Copying" aria-valuenow={Math.round(part * 100)} className="h-1.5 overflow-hidden rounded-full bg-active">
            <div className="h-full bg-chalk transition-[width] duration-100" style={{ width: `${part * 100}%` }} />
          </div>
          <p className="data mt-2 text-ink-2">{formatSize(progress[0])} of {formatSize(progress[1])}</p>
        </div>
      ) : (
        <form id="export" onSubmit={(event) => void run(event)}>
          <NameField value={name} error={error} placeholder="Name of the new folder" onChange={(name) => { setName(name); setError(null); }} />
          <p className="mb-1.5 font-medium">Where</p>
          <div className="flex items-center gap-2">
            <Button onClick={() => void choose()}><Folder size={16} />{target ? "Change" : "Choose folder"}</Button>
            <span title={target} className="data min-w-0 flex-1 truncate text-ink-2 [direction:rtl]"><bdi>{target}</bdi></span>
          </div>
          <p className="data mt-3 text-ink-3">{size && `${countOf(size.files, "file")}, ${formatSize(size.bytes)}`}</p>
          {size !== null && size.missing > 0 && (
            <div className="mt-2"><Notice tone="warn">{countOf(size.missing, "file")} {size.missing === 1 ? "is" : "are"} missing and will be left out.</Notice></div>
          )}
        </form>
      )}
    </Dialog>
  );
}
