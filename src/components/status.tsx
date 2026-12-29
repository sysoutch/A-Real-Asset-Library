import { CircleNotch, Warning, WarningCircle } from "@phosphor-icons/react";
import type { ReactNode } from "react";
import { cn } from "@/lib/utils";

export const Spinner = () => <CircleNotch size={16} className="animate-spin text-ink-3" />;

/** Something about an asset or a folder that the user should know. */
export function Notice({ tone, children, action }: { tone: "warn" | "danger"; children: ReactNode; action?: ReactNode }) {
  const Sign = tone === "warn" ? Warning : WarningCircle;
  return (
    <div className="flex gap-2 rounded-md bg-raised px-3 py-2.5">
      <Sign size={16} weight="fill" className={cn("mt-px shrink-0", tone === "warn" ? "text-warn" : "text-danger")} />
      <div className="min-w-0 flex-1 text-ink-2">
        <div className="select-text break-words">{children}</div>
        {action && <div className="mt-2">{action}</div>}
      </div>
    </div>
  );
}
