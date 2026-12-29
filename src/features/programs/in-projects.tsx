import { Plus } from "@phosphor-icons/react";
import { useEffect, useState } from "react";
import { Button } from "@/components/ui/button";
import { Menu } from "@/components/ui/menu";
import { Tooltip } from "@/components/ui/tooltip";
import { importInto } from "@/lib/actions";
import { api, type Import } from "@/lib/api";
import { useConnections } from "@/stores/connections";
import { useLibraries } from "@/stores/libraries";
import { ProgramMark } from "./marks";
import { ProjectChoices } from "./project-choices";
import { STATUS } from "./status";

/** The projects of other programs that an asset is in, and how its files there are doing. */
export function InProjects({ ids }: { ids: number[] }) {
  const connections = useConnections((now) => now.connections);
  const version = useConnections((now) => now.version);
  const scans = useLibraries((now) => now.version);
  const [imports, setImports] = useState<Import[]>([]);
  const id = ids.length === 1 ? ids[0] : undefined;
  useEffect(() => {
    if (id === undefined) return setImports([]);
    let current = true;
    void api.importsOfAsset(id).then((found) => current && setImports(found), () => {});
    return () => void (current = false);
  }, [id, version, scans]);
  return (
    <div className="flex flex-wrap gap-1">
      {imports.map((one) => {
        const connection = connections.find((other) => other.id === one.connectionId);
        if (!connection || one.assetId !== id) return null;
        const { label, icon: Sign, color } = STATUS[one.status];
        return (
          <Tooltip key={one.id} text={`${label}: ${one.targets.at(-1)?.[1] ?? ""}`}>
            <button
              type="button"
              aria-label={`${connection.name}, ${label}. Import again`}
              onClick={() => void importInto(connection, ids)}
              className="flex h-6 max-w-full items-center gap-1.5 rounded-md bg-hover px-1.5 hover:bg-active"
            >
              <ProgramMark id={connection.program} size={13} />
              <span className="min-w-0 truncate">{connection.name}</span>
              <Sign size={13} weight="fill" className={`shrink-0 ${color}`} />
            </button>
          </Tooltip>
        );
      })}
      <Menu
        trigger={
          <Button variant="ghost" size="sm" aria-label="Import into a project" className="h-6 px-1.5 text-ink-3">
            <Plus size={12} weight="bold" />
            {imports.length === 0 && "Import into a project"}
          </Button>
        }
      >
        <ProjectChoices ids={ids} />
      </Menu>
    </div>
  );
}
