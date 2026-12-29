import { Desktop, Moon, Sun } from "@phosphor-icons/react";
import { useEffect, useState, type ReactNode } from "react";
import { toast } from "sonner";
import { Button } from "@/components/ui/button";
import { Choice, Switch } from "@/components/ui/controls";
import { Dialog } from "@/components/ui/dialog";
import { Programs } from "@/features/programs/programs";
import { attempt, scanEverything } from "@/lib/actions";
import { api, type Storage } from "@/lib/api";
import { formatSize } from "@/lib/format";
import { useDialogs } from "@/stores/dialogs";
import { useLayout } from "@/stores/layout";

function Setting({ label, about, htmlFor, children }: { label: string; about: ReactNode; htmlFor?: string; children: ReactNode }) {
  return (
    <div className="flex items-center gap-6 border-t py-3.5 first:border-t-0 first:pt-0">
      <div className="min-w-0 flex-1">
        <label htmlFor={htmlFor} className="font-medium">{label}</label>
        <p className="break-words text-ink-3">{about}</p>
      </div>
      {children}
    </div>
  );
}

export function Settings() {
  const theme = useLayout((now) => now.theme);
  const [watching, setWatching] = useState<boolean | null>(null);
  const [storage, setStorage] = useState<Storage | null>(null);
  const { close } = useDialogs.getState();
  useEffect(() => {
    void attempt(async () => setWatching(await api.watching()));
    void attempt(async () => setStorage(await api.storage()));
  }, []);
  return (
    <Dialog title="Settings" className="w-[min(600px,calc(100vw-32px))]" onClose={close}>
      <Setting label="Theme" about="Neutral gray, so it does not tint what you judge.">
        <Choice
          label="Theme"
          value={theme}
          onChange={(theme) => useLayout.getState().set({ theme })}
          options={[
            { value: "dark", label: "Dark", icon: <Moon size={14} /> },
            { value: "light", label: "Light", icon: <Sun size={14} /> },
            { value: "system", label: "As Windows", icon: <Desktop size={14} /> },
          ]}
        />
      </Setting>
      <Setting htmlFor="watching" label="Watch folders" about="Scans a folder again when files in it change. Network drives often do not report changes.">
        {watching !== null && (
          <Switch
            id="watching"
            checked={watching}
            onChange={(on) => {
              setWatching(on);
              void attempt(() => api.setWatching(on)).then((done) => !done && setWatching(!on));
            }}
          />
        )}
      </Setting>
      <Setting label="Scan all folders" about="Finds new, changed and missing files. F5 does the same.">
        <Button onClick={() => { scanEverything(); close(); }}>Scan now</Button>
      </Setting>
      <Setting label="Thumbnails" about={storage ? `They take ${formatSize(storage.pictures)}, and are made again when needed.` : "…"}>
        <Button
          disabled={!storage || storage.pictures === 0}
          onClick={() =>
            void attempt(async () => {
              await api.clearPictures();
              setStorage(await api.storage());
              toast.success("Thumbnails removed");
            })
          }
        >
          Remove
        </Button>
      </Setting>
      <Setting label="Data folder" about={<span className="data select-text">{storage?.folder}</span>}>
        <span className="data shrink-0 text-ink-2">{storage && formatSize(storage.database)}</span>
      </Setting>
      <Programs />
    </Dialog>
  );
}
