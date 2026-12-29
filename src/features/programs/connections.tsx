import { ArrowSquareIn, ClockCounterClockwise, DotsThree, FolderOpen, Play, Plugs, PlugsConnected } from "@phosphor-icons/react";
import { useEffect, useState } from "react";
import { Notice } from "@/components/status";
import { Button } from "@/components/ui/button";
import { Menu, MenuItem, MenuLine } from "@/components/ui/menu";
import { Section } from "@/features/inspector/parts";
import { attempt, importInto } from "@/lib/actions";
import { api, type Collection, type Connection, type Import, type ImportStatus } from "@/lib/api";
import { formatCount } from "@/lib/format";
import { useConnections } from "@/stores/connections";
import { useDialogs } from "@/stores/dialogs";
import { useLibraries } from "@/stores/libraries";
import { ProgramMark } from "./marks";
import { STATUS } from "./status";
import { FILES } from "@/lib/platform";

/** In this order, what needs a look first. */
const TELLING: ImportStatus[] = ["bothChanged", "outdated", "changedThere", "removed"];

function useImports(connection: Connection): Import[] | null {
  const [imports, setImports] = useState<Import[] | null>(null);
  const version = useConnections((now) => now.version);
  const scans = useLibraries((now) => now.version);
  useEffect(() => {
    let current = true;
    void api.imports(connection.id).then((found) => current && setImports(found), () => {});
    return () => void (current = false);
  }, [connection.id, version, scans]);
  return imports;
}

function Card({ connection, collection }: { connection: Connection; collection: Collection }) {
  const imports = useImports(connection);
  const { open } = useDialogs.getState();
  const start = () => void attempt(() => api.openProject(connection.id));
  const show = () => void attempt(() => api.showPath(connection.path));
  return (
    <li className="rounded-md bg-raised p-3">
      <div className="flex items-center gap-2.5">
        <ProgramMark id={connection.program} size={22} />
        <div className="min-w-0 flex-1">
          <p className="truncate font-medium" title={connection.name}>{connection.name}</p>
          <p className="truncate text-xs text-ink-3">{connection.programName}</p>
        </div>
        <Menu
          align="end"
          trigger={
            <Button variant="ghost" size="icon" aria-label={`More about ${connection.name}`}>
              <DotsThree size={18} weight="bold" />
            </Button>
          }
        >
          <MenuItem icon={<Play size={15} />} disabled={!connection.there} onSelect={start}>Open in {connection.programName}</MenuItem>
          <MenuItem icon={<FolderOpen size={15} />} disabled={!connection.there} onSelect={show}>Show in {FILES}</MenuItem>
          <MenuItem icon={<ClockCounterClockwise size={15} />} onSelect={() => open({ name: "history", connection })}>History…</MenuItem>
          <MenuLine />
          <MenuItem icon={<Plugs size={15} />} onSelect={() => open({ name: "disconnect", connection })}>Disconnect…</MenuItem>
        </Menu>
      </div>
      {!connection.there && (
        <div className="mt-2.5"><Notice tone="warn">{connection.path} cannot be reached.</Notice></div>
      )}
      {imports && connection.there && (
        <ul className="mt-2.5 flex flex-col gap-1 text-ink-2">
          <li className="flex justify-between gap-2">
            <span>Imported</span>
            <span className="data">{formatCount(imports.length)} of {formatCount(collection.assets)}</span>
          </li>
          {TELLING.map((status) => {
            const count = imports.filter((one) => one.status === status).length;
            if (count === 0) return null;
            const { label, icon: Sign, color } = STATUS[status];
            return (
              <li key={status} className="flex items-center gap-1.5">
                <Sign size={14} weight="fill" className={`shrink-0 ${color}`} />
                <span className="flex-1">{label}</span>
                <span className="data">{formatCount(count)}</span>
              </li>
            );
          })}
        </ul>
      )}
      <div className="mt-3 flex gap-2">
        <Button size="sm" className="flex-1" disabled={!connection.there || collection.assets === 0} onClick={() => void importInto(connection)}>
          <ArrowSquareIn size={15} />
          Import all…
        </Button>
        <Button size="sm" variant="ghost" disabled={!connection.there} onClick={start}>
          <Play size={15} />
          Open
        </Button>
      </div>
    </li>
  );
}

/** The projects of other programs that belong to a project. */
export function Connections({ collection }: { collection: Collection }) {
  const connections = useConnections((now) => now.connections).filter((one) => one.collectionId === collection.id);
  const connect = () => useDialogs.getState().open({ name: "connect", collection });
  return (
    <Section title="Programs">
      {connections.length === 0 && (
        <p className="mb-3 text-ink-3">Connect the project in your game engine, to bring these assets into it.</p>
      )}
      {connections.length > 0 && (
        <ul className="mb-2 flex flex-col gap-2">
          {connections.map((connection) => <Card key={connection.id} connection={connection} collection={collection} />)}
        </ul>
      )}
      <Button size="sm" variant={connections.length > 0 ? "ghost" : "secondary"} onClick={connect}>
        <PlugsConnected size={15} />
        {connections.length > 0 ? "Connect another" : "Connect a program…"}
      </Button>
    </Section>
  );
}
