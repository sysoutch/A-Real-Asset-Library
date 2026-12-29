import { ArrowSquareOut } from "@phosphor-icons/react";
import { toast } from "sonner";
import { MenuItem } from "@/components/ui/menu";
import { attempt } from "@/lib/actions";
import { api, type Asset, type Program } from "@/lib/api";
import { useConnections } from "@/stores/connections";
import { ProgramMark } from "./marks";

/** The programs on this computer that can open an asset. */
export function usePrograms(asset: Asset | undefined): Program[] {
  const programs = useConnections((now) => now.programs);
  return asset ? programs.filter((program) => program.chosen && program.shows.includes(asset.format)) : [];
}

/** Opens an asset, with the program that Windows has for it or with another one. */
export function OpenChoices({ asset }: { asset: Asset }) {
  const show = (program: Program) =>
    attempt(async () => {
      // Large programs show nothing for a while.
      toast(`Opening ${asset.name} in ${program.name}`);
      await api.showInProgram(program.id, asset.id);
    });
  return (
    <>
      <MenuItem icon={<ArrowSquareOut size={15} />} onSelect={() => void attempt(() => api.openFile(asset.id))}>Its usual program</MenuItem>
      {usePrograms(asset).map((program) => (
        <MenuItem key={program.id} icon={<ProgramMark id={program.id} size={15} />} onSelect={() => void show(program)}>
          {program.name}
        </MenuItem>
      ))}
    </>
  );
}
