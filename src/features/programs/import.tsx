import { CaretDown, CheckCircle, Info, Prohibit, Warning, type Icon } from "@phosphor-icons/react";
import { useEffect, useMemo, useState, type ReactNode } from "react";
import { Notice, Spinner } from "@/components/status";
import { Button } from "@/components/ui/button";
import { Choice, Input } from "@/components/ui/controls";
import { Dialog } from "@/components/ui/dialog";
import { close } from "@/features/dialogs/library-dialogs";
import { attempt, renewConnections } from "@/lib/actions";
import { api, messageOf, type CheckedImport, type Connection, type ImportOptions, type ImportReport } from "@/lib/api";
import { countOf } from "@/lib/format";
import { colorOf, KIND_INFO } from "@/lib/kinds";
import { cn } from "@/lib/utils";
import { ProgramMark } from "./marks";
import { FILES } from "@/lib/platform";

/** Typing should not check after each letter. */
const PAUSE = 250;
/** Nobody reads further, and the numbers at the bottom count all of them. */
const MOST_ROWS = 300;
const CENTIMETERS = 100;

const ACTIONS: Record<CheckedImport["action"], string> = {
  add: "New",
  update: "Update",
  replace: "Replace",
  copy: "Another copy",
  skip: "Already there",
  impossible: "Not possible",
};

const LEVELS: Record<CheckedImport["findings"][number]["level"], { icon: Icon; color: string }> = {
  info: { icon: Info, color: "text-ink-3" },
  loss: { icon: Warning, color: "text-warn" },
  blocker: { icon: Prohibit, color: "text-danger" },
};

const willRun = (one: CheckedImport) => one.action !== "skip" && one.action !== "impossible";

/** A path with a slash at its end is a folder that the program itself will fill. */
const isFolder = (file: CheckedImport["files"][number]) => file.path.endsWith("/");
const amountOf = (files: CheckedImport["files"]) => countOf(files.length, files.every(isFolder) ? "folder" : "file");

/** Work of the user in the project that an import would touch, or keeps away from. */
function aboutChanges(one: CheckedImport): CheckedImport["findings"] {
  if (one.status !== "changedThere" && one.status !== "bothChanged") return [];
  if (one.action === "skip") return [{ level: "info", text: "Its files were changed in the project, so they are left alone." }];
  if (one.files.some((file) => file.replaces)) return [{ level: "loss", text: "Its files were changed in the project. Replacing them loses that." }];
  return [];
}

/** What needs a look comes first. */
function order(one: CheckedImport): number {
  if (one.action === "impossible") return 0;
  if (one.action === "skip") return 3;
  return [...aboutChanges(one), ...one.findings].some((finding) => finding.level === "loss") ? 1 : 2;
}

function Setting({ label, children }: { label: string; children: ReactNode }) {
  return (
    <div className="flex min-h-8 items-center justify-between gap-4">
      <span className="text-ink-2">{label}</span>
      {children}
    </div>
  );
}

function Row({ one, room }: { one: CheckedImport; room: boolean }) {
  const [open, setOpen] = useState(false);
  const Sign = KIND_INFO[one.kind].icon;
  const replaced = one.files.filter((file) => file.replaces);
  const findings = [...aboutChanges(one), ...one.findings];
  return (
    <li className="border-t py-2 first:border-t-0">
      <div className="flex items-center gap-2.5">
        <Sign size={16} weight="fill" style={{ color: colorOf(one.kind) }} className="shrink-0" />
        <span title={one.name} className={cn("min-w-0 flex-1 truncate font-medium", !willRun(one) && "text-ink-3")}>{one.name}</span>
        <span className={cn("shrink-0 text-xs", one.action === "impossible" ? "text-danger" : "text-ink-3")}>{ACTIONS[one.action]}</span>
        {one.files.length > 0 ? (
          <Button variant="ghost" size="sm" aria-expanded={open} onClick={() => setOpen(!open)} className="data h-6 w-[74px] justify-end px-1.5 text-xs text-ink-3">
            {amountOf(one.files)}
            <CaretDown size={10} weight="bold" className={cn("transition-transform", open && "rotate-180")} />
          </Button>
        ) : room && <span className="w-[74px]" />}
      </div>
      {findings.length > 0 && (
        <ul className="mt-0.5 flex flex-col gap-0.5 pl-[26px]">
          {findings.map((finding) => {
            const { icon: Mark, color } = LEVELS[finding.level];
            return (
              <li key={finding.text} className="flex gap-1.5 text-ink-2">
                <Mark size={14} weight="fill" className={cn("mt-0.5 shrink-0", color)} />
                <span className="min-w-0 break-words select-text">{finding.text}</span>
              </li>
            );
          })}
        </ul>
      )}
      {open && (
        <ul className="data mt-1 flex flex-col gap-0.5 pl-[26px] text-xs">
          {one.files.map((file) => (
            <li key={file.path} className="flex justify-between gap-3">
              <span className="min-w-0 break-all text-ink-2 select-text">{file.path}</span>
              <span className={cn("shrink-0", file.replaces ? "text-warn" : "text-ink-3")}>{file.replaces ? `${file.how}, replaces` : file.how}</span>
            </li>
          ))}
        </ul>
      )}
      {!open && replaced.length > 0 && <p className="data mt-0.5 pl-[26px] text-xs text-ink-3">Replaces {replaced.some(isFolder) ? "the files" : countOf(replaced.length, "file")} that the app imported</p>}
    </li>
  );
}

/** Shows what an import would do, and does it. */
export function Import({ connection, ids }: { connection: Connection; ids: number[] }) {
  // What to do with assets that are there already is decided each time.
  const [options, setOptions] = useState<ImportOptions>({ ...connection.options, existing: "skip" });
  const [checked, setChecked] = useState<CheckedImport[] | null>(null);
  const [checking, setChecking] = useState(true);
  const [error, setError] = useState<string | null>(null);
  const [progress, setProgress] = useState<{ done: number; total: number; name: string } | null>(null);
  const [report, setReport] = useState<ImportReport | null>(null);
  const change = (part: Partial<ImportOptions>) => setOptions((now) => ({ ...now, ...part }));

  useEffect(() => {
    let current = true;
    setChecking(true);
    const timer = window.setTimeout(async () => {
      try {
        const found = await api.checkImport(connection.id, ids, options);
        if (!current) return;
        setChecked(found);
        setError(null);
      } catch (problem) {
        if (current) setError(messageOf(problem));
      }
      if (current) setChecking(false);
    }, checked ? PAUSE : 0);
    return () => {
      current = false;
      clearTimeout(timer);
    };
  }, [connection.id, ids, options]);

  const rows = useMemo(() => [...(checked ?? [])].sort((a, b) => order(a) - order(b)), [checked]);
  const uses = new Set(rows.flatMap((one) => one.uses));
  const running = rows.filter(willRun);
  const files = running.flatMap((one) => one.files);
  const replaced = files.filter((file) => file.replaces);
  const known = rows.some((one) => one.status !== null && one.status !== "removed" && one.status !== "outdated");
  const several = ids.length > 1;

  const run = async () => {
    setProgress({ done: 0, total: 1, name: "" });
    try {
      setReport(await api.importAssets(connection.id, ids, options, (done, total, name) => setProgress({ done, total, name })));
    } catch (problem) {
      setError(messageOf(problem));
    }
    setProgress(null);
    await renewConnections().catch(() => {});
  };

  const title = several ? `Import ${countOf(ids.length, "asset")}` : `Import ${rows[0]?.name ?? "asset"}`;
  const about = (
    <span className="flex items-center gap-1.5">
      <ProgramMark id={connection.program} size={14} />
      <span title={connection.path} className="min-w-0 truncate">Into {connection.name}, a project of {connection.programName}</span>
    </span>
  );
  const wide = "w-[min(720px,calc(100vw-32px))]";

  if (report) return <Done report={report} connection={connection} className={wide} />;
  if (progress) {
    const part = progress.done / Math.max(progress.total, 1);
    return (
      <Dialog title={title} about={about} className={wide} onClose={() => void api.stopImport()} actions={<Button onClick={() => void api.stopImport()}>Stop</Button>}>
        <div role="progressbar" aria-label="Importing" aria-valuenow={Math.round(part * 100)} className="h-1.5 overflow-hidden rounded-full bg-active">
          <div className="h-full bg-chalk transition-[width] duration-100" style={{ width: `${Math.max(part, 0.02) * 100}%` }} />
        </div>
        <p className="mt-2 truncate text-ink-2">{progress.name}</p>
      </Dialog>
    );
  }
  return (
    <Dialog
      title={title}
      about={about}
      className={wide}
      onClose={close}
      actions={
        <>
          <p className="mr-auto flex min-w-0 items-center gap-2 self-center text-ink-3">
            {checking ? <><Spinner />Checking…</> : running.length === 0 ? "Nothing to import" : `Writes ${amountOf(files)}`}
          </p>
          <Button onClick={close}>Cancel</Button>
          <Button variant="primary" disabled={checking || error !== null || running.length === 0} onClick={() => void run()}>
            {replaced.length > 0 ? `Import and replace ${replaced.some(isFolder) ? countOf(replaced.length, "asset") : countOf(replaced.length, "file")}` : several && running.length > 0 ? `Import ${countOf(running.length, "asset")}` : "Import"}
          </Button>
        </>
      }
    >
      <div className="grid gap-x-10 gap-y-1 pb-3 sm:grid-cols-2">
        <Setting label="Folder">
          <Input aria-label="Folder" value={options.folder} maxLength={120} placeholder="None" onChange={(event) => change({ folder: event.target.value })} className="h-7 w-44" />
        </Setting>
        {uses.has("largest") && (
          <Setting label="Largest texture">
            <Choice
              label="Largest texture"
              value={String(options.largest ?? 0)}
              onChange={(value) => change({ largest: Number(value) || null })}
              options={[{ value: "0", label: "Any" }, { value: "4096", label: "4K" }, { value: "2048", label: "2K" }, { value: "1024", label: "1K" }]}
            />
          </Setting>
        )}
        {uses.has("normals") && (
          <Setting label="Normal maps">
            <Choice
              label="Normal maps"
              value={options.normals}
              onChange={(normals) => change({ normals })}
              options={[{ value: "detect", label: "Detect" }, { value: "up", label: "OpenGL" }, { value: "down", label: "DirectX" }]}
            />
          </Setting>
        )}
        {uses.has("transparency") && (
          <Setting label="Opacity">
            <Choice
              label="Opacity"
              value={options.transparency}
              onChange={(transparency) => change({ transparency })}
              options={[{ value: "holes", label: "Holes" }, { value: "glass", label: "See-through" }]}
            />
          </Setting>
        )}
        {uses.has("depth") && (
          <Setting label="Depth of heights">
            <span className="flex items-center gap-2">
              <Input
                type="number"
                aria-label="Depth of heights in centimeters"
                min={0}
                max={100}
                step={0.5}
                value={Math.round(options.depth * CENTIMETERS * 10) / 10}
                onChange={(event) => change({ depth: Math.min(Math.max(Number(event.target.value) || 0, 0), 100) / CENTIMETERS })}
                className="data h-7 w-20"
              />
              <span className="text-ink-3">cm</span>
            </span>
          </Setting>
        )}
        {(known || options.existing !== "skip") && (
          <Setting label="Already there">
            <Choice
              label="Already there"
              value={options.existing}
              onChange={(existing) => change({ existing })}
              options={[{ value: "skip", label: "Leave" }, { value: "replace", label: "Replace" }, { value: "copy", label: "Copy" }]}
            />
          </Setting>
        )}
      </div>
      {error && <div className="mb-3"><Notice tone="danger">{error}</Notice></div>}
      <ul className={cn("border-t transition-opacity", checking && checked && "opacity-60")}>
        {rows.slice(0, MOST_ROWS).map((one) => <Row key={one.id} one={one} room={files.length > 0} />)}
        {rows.length > MOST_ROWS && <li className="border-t py-2 text-ink-3">And {countOf(rows.length - MOST_ROWS, "more asset")}</li>}
      </ul>
    </Dialog>
  );
}

function Done({ report, connection, className }: { report: ImportReport; connection: Connection; className: string }) {
  const done = report.imported + report.updated;
  const parts = [
    report.imported > 0 && `${countOf(report.imported, "asset")} imported`,
    report.updated > 0 && `${countOf(report.updated, "asset")} updated`,
    report.skipped > 0 && `${countOf(report.skipped, "asset")} left as they were`,
  ].filter(Boolean);
  return (
    <Dialog
      title={report.stopped ? "Stopped" : done > 0 ? "Import finished" : "Nothing was imported"}
      className={className}
      onClose={close}
      actions={
        <>
          <Button onClick={() => void attempt(() => api.showPath(connection.path))}>Show in {FILES}</Button>
          <Button onClick={() => void attempt(() => api.openProject(connection.id))}>Open in {connection.programName}</Button>
          <Button variant="primary" onClick={close}>Done</Button>
        </>
      }
    >
      {parts.length > 0 && (
        <p className="flex items-center gap-2">
          <CheckCircle size={18} weight="fill" className="shrink-0 text-ink-2" />
          {parts.join(", ")}. {countOf(report.files, "file")} written into {connection.name}.
        </p>
      )}
      {report.stopped && done === 0 && <p className="text-ink-2">Nothing was changed in {connection.name}.</p>}
      {done > 0 && connection.after && <p className="mt-2 text-ink-2">{connection.after}</p>}
      {report.failed.length > 0 && (
        <div className="mt-3">
          <p className="font-medium">{countOf(report.failed.length, "asset")} could not be imported</p>
          <ul className="mt-1 flex flex-col">
            {report.failed.map(([name, why]) => (
              <li key={name + why} className="border-t py-2 first:border-t-0">
                <p className="font-medium">{name}</p>
                <p className="break-words text-ink-2 select-text">{why}</p>
              </li>
            ))}
          </ul>
        </div>
      )}
    </Dialog>
  );
}
