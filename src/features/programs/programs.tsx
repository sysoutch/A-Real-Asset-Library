import { useEffect } from "react";
import { open } from "@tauri-apps/plugin-dialog";
import { Button } from "@/components/ui/button";
import { attempt } from "@/lib/actions";
import { api, type Program } from "@/lib/api";
import { IS_WINDOWS } from "@/lib/platform";
import { useConnections } from "@/stores/connections";
import { versionOf } from "./connect";
import { ProgramMark } from "./marks";

/** The programs that the app works with, for the settings. */
export function Programs() {
  const programs = useConnections((now) => now.programs);
  const load = () => attempt(() => useConnections.getState().loadPrograms());
  useEffect(() => void load(), []);
  const choose = (program: Program) =>
    attempt(async () => {
      const path = await open({ title: `Where is ${program.name}?`, filters: IS_WINDOWS ? [{ name: "Programs", extensions: ["exe"] }] : [] });
      if (!path) return;
      await api.chooseProgram(program.id, path);
      await load();
    });
  return (
    <section aria-label="Programs" className="border-t pt-3.5">
      <h3 className="font-medium">Programs</h3>
      <p className="text-ink-3">This app imports into their projects, or opens assets in them.</p>
      <ul className="mt-2 flex flex-col">
        {programs.map((program) => {
          const { chosen } = program;
          return (
            <li key={program.id} className="flex items-center gap-3 py-2">
              <ProgramMark id={program.id} size={20} />
              <div className="min-w-0 flex-1">
                <p className="font-medium">
                  {program.name} <span className="data font-normal text-ink-3">{versionOf(program)}</span>
                </p>
                {chosen && <p title={chosen.path} className="data truncate text-xs text-ink-3">{chosen.path}</p>}
                {chosen && !program.tested && <p className="text-xs text-ink-3">Not tried with the real program yet. This app goes by what its maker documents.</p>}
                {!chosen && <p className="text-xs text-ink-3">{program.project ? "Imports into projects" : "Opens assets"}, once it is installed.</p>}
                {chosen?.untested && <p className="text-xs text-warn">Newer than {program.tested}, the newest that this app was tested with.</p>}
              </div>
              {program.byHand && (
                <Button size="sm" variant="ghost" onClick={() => void attempt(() => api.chooseProgram(program.id, null)).then(load)}>Reset</Button>
              )}
              <Button size="sm" onClick={() => void choose(program)}>{chosen ? "Change…" : "Choose…"}</Button>
            </li>
          );
        })}
      </ul>
    </section>
  );
}
