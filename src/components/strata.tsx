import { KINDS, type Kind } from "@/lib/api";
import { formatCount } from "@/lib/format";
import { colorOf, KIND_INFO } from "@/lib/kinds";
import { cn } from "@/lib/utils";

interface Props {
  kinds: Partial<Record<Kind, number>>;
  className?: string;
}

/** What a library is made of: one layer for each category, as wide as its share. */
export function Strata({ kinds, className }: Props) {
  const layers = KINDS.filter((kind) => kinds[kind]);
  const text = layers.map((kind) => `${formatCount(kinds[kind]!)} ${KIND_INFO[kind].many}`).join(", ");
  return (
    <div role="img" aria-label={text || "Empty"} className={cn("flex gap-px overflow-hidden rounded-[2px]", className)}>
      {layers.length === 0 && <div className="flex-1 bg-active" />}
      {layers.map((kind) => (
        // A small share still gets a visible line.
        <div key={kind} style={{ flexGrow: kinds[kind], background: colorOf(kind) }} className="min-w-[3px] basis-0" />
      ))}
    </div>
  );
}
