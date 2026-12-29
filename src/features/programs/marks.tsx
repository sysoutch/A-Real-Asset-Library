import gem from "@/assets/a-real-engine.png";
import type { ProgramId } from "@/lib/api";

/** The sign of a program, so that nobody has to read its name. */
export function ProgramMark({ id, size = 16 }: { id: ProgramId; size?: number }) {
  switch (id) {
    case "aRealEngine":
      return <img src={gem} alt="" width={size} height={size} draggable={false} className="shrink-0" />;
  }
}
