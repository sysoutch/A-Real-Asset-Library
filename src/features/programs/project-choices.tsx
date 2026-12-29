import { Plugs } from "@phosphor-icons/react";
import { MenuItem, MenuLine } from "@/components/ui/menu";
import { importInto } from "@/lib/actions";
import { useConnections } from "@/stores/connections";
import { useDialogs } from "@/stores/dialogs";
import { ProgramMark } from "./marks";

/** The connected projects, to import assets into one. */
export function ProjectChoices({ ids }: { ids: number[] }) {
  const connections = useConnections((now) => now.connections);
  return (
    <>
      {connections.map((connection) => (
        <MenuItem
          key={connection.id}
          icon={<ProgramMark id={connection.program} size={15} />}
          disabled={ids.length === 0 || !connection.there}
          onSelect={() => void importInto(connection, ids)}
        >
          {connection.name}…
        </MenuItem>
      ))}
      {connections.length > 0 && <MenuLine />}
      <MenuItem icon={<Plugs size={15} />} onSelect={() => useDialogs.getState().open({ name: "connect", ids })}>
        Connect a project…
      </MenuItem>
    </>
  );
}
