import { CircleNotch, StopCircle } from "@phosphor-icons/react";
import { Button } from "@/components/ui/button";
import { Tooltip } from "@/components/ui/tooltip";
import { attempt } from "@/lib/actions";
import { api, type ScanStatus } from "@/lib/api";
import { countOf, formatCount, lastPart } from "@/lib/format";
import { useLibraries } from "@/stores/libraries";

function describe({ stage, done, total }: NonNullable<ScanStatus["current"]>["progress"]) {
  if (stage === "looking") return done > 0 ? `Found ${countOf(done, "file")}` : "Looking for files";
  if (stage === "reading") return `Read ${formatCount(done)} of ${formatCount(total)}`;
  if (stage === "comparing") return total > 0 ? `Compared ${formatCount(done)} of ${formatCount(total)}` : "Looking for duplicates";
  return "Sorting";
}

/** What the scanner does right now. Not there when it rests. */
export function ScanBar({ open }: { open: boolean }) {
  const { current, waiting } = useLibraries((now) => now.scan);
  if (!current) return null;
  const { progress } = current;
  const share = (progress.stage === "reading" || progress.stage === "comparing") && progress.total > 0 ? progress.done / progress.total : null;
  const name = lastPart(current.path);
  const text = describe(progress);
  if (!open) {
    return (
      <Tooltip side="right" text={`${name}: ${text}. Click to stop.`}>
        <Button variant="ghost" size="icon" aria-label="Stop scanning" onClick={() => void attempt(api.stopScans)} className="mx-auto mb-2 w-9">
          <CircleNotch size={16} className="animate-spin" />
        </Button>
      </Tooltip>
    );
  }
  return (
    <div role="status" className="shrink-0 border-t px-3 pt-2 pb-3">
      <div className="flex items-center gap-2">
        <div className="min-w-0 flex-1">
          <p className="truncate font-medium">{name}</p>
          <p className="data truncate text-xs text-ink-3">
            {text}
            {waiting.length > 0 && `, ${formatCount(waiting.length)} more to go`}
          </p>
        </div>
        <Tooltip text="Stop. What was found stays." side="top">
          <Button variant="ghost" size="icon" aria-label="Stop scanning" onClick={() => void attempt(api.stopScans)}>
            <StopCircle size={17} />
          </Button>
        </Tooltip>
      </div>
      <div className="mt-2 h-[3px] overflow-hidden rounded-full bg-active">
        <div
          style={{ width: share === null ? "100%" : `${Math.max(share * 100, 2)}%` }}
          className={share === null ? "h-full animate-pulse bg-ink-3" : "h-full bg-chalk transition-[width] duration-100"}
        />
      </div>
    </div>
  );
}
