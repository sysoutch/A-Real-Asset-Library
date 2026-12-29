import { useEffect, useState } from "react";
import { Button } from "@/components/ui/button";
import { Dialog } from "@/components/ui/dialog";
import { close } from "@/features/dialogs/library-dialogs";
import { attempt } from "@/lib/actions";
import { api, type Connection, type ImportEvent } from "@/lib/api";
import { countOf, formatTime } from "@/lib/format";
import { cn } from "@/lib/utils";

const WHAT: Record<ImportEvent["what"], string> = { imported: "Imported", updated: "Updated", failed: "Failed" };

/** What the app did in a project. */
export function History({ connection }: { connection: Connection }) {
  const [events, setEvents] = useState<ImportEvent[] | null>(null);
  useEffect(() => void attempt(async () => setEvents(await api.importHistory(connection.id))), [connection.id]);
  return (
    <Dialog
      title={`History of ${connection.name}`}
      className="w-[min(640px,calc(100vw-32px))]"
      onClose={close}
      actions={<Button variant="primary" onClick={close}>Done</Button>}
    >
      {events?.length === 0 && <p className="text-ink-3">Nothing was imported yet.</p>}
      <ul className="flex flex-col">
        {events?.map((event) => {
          const files = event.detail.split("\n");
          return (
            <li key={event.id} className="border-t py-2.5 first:border-t-0 first:pt-0">
              <div className="flex items-baseline justify-between gap-3">
                <p className="min-w-0 truncate"><span className="font-medium">{event.assetName}</span></p>
                <p className="data shrink-0 text-xs text-ink-3">
                  <span className={cn(event.what === "failed" && "text-danger")}>{WHAT[event.what]}</span> {formatTime(event.at)}
                </p>
              </div>
              {event.what === "failed" ? (
                <p className="break-words text-ink-2 select-text">{event.detail}</p>
              ) : (
                <p title={event.detail} className="data truncate text-xs text-ink-3">
                  {files.length > 1 ? `${countOf(files.length, "file")}: ` : ""}{files.join(", ")}
                </p>
              )}
            </li>
          );
        })}
      </ul>
    </Dialog>
  );
}
