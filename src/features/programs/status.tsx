import { ArrowsClockwise, CheckCircle, PencilSimple, Warning, XCircle, type Icon } from "@phosphor-icons/react";
import type { ImportStatus } from "@/lib/api";

/** What happened since an import, and how it looks. */
export const STATUS: Record<ImportStatus, { label: string; icon: Icon; color: string }> = {
  upToDate: { label: "Up to date", icon: CheckCircle, color: "text-ink-3" },
  outdated: { label: "Newer in the library", icon: ArrowsClockwise, color: "text-warn" },
  changedThere: { label: "Changed in the project", icon: PencilSimple, color: "text-ink-2" },
  bothChanged: { label: "Changed on both sides", icon: Warning, color: "text-warn" },
  removed: { label: "Removed from the project", icon: XCircle, color: "text-ink-3" },
};
