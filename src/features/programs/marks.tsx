import { siAutodesk, siBlender, siCinema4d, siSketchup, siUnity, siUnrealengine } from "simple-icons";
import gem from "@/assets/a-real-engine.png";
import type { ProgramId } from "@/lib/api";

/** Marks that are black or white by themselves take the color of the text. */
const MARKS: Record<Exclude<ProgramId, "aRealEngine">, { path: string; color?: string }> = {
  blender: { path: siBlender.path, color: "#E87D0D" },
  unity: { path: siUnity.path },
  unreal: { path: siUnrealengine.path },
  // Its own blue is too dark for a dark window.
  cinema4d: { path: siCinema4d.path, color: "#4A7BE0" },
  // There is no free mark of 3ds Max, so this is the one of its maker.
  max: { path: siAutodesk.path },
  sketchup: { path: siSketchup.path, color: "#2A8CC9" },
};

/** The sign of a program, so that nobody has to read its name. */
export function ProgramMark({ id, size = 16 }: { id: ProgramId; size?: number }) {
  if (id === "aRealEngine") {
    return <img src={gem} alt="" width={size} height={size} draggable={false} className="shrink-0" />;
  }
  const { path, color } = MARKS[id];
  return (
    <svg viewBox="0 0 24 24" width={size} height={size} aria-hidden className="shrink-0" fill={color ?? "currentColor"}>
      <path d={path} />
    </svg>
  );
}
