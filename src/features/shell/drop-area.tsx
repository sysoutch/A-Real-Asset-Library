import { FolderPlus } from "@phosphor-icons/react";
import { getCurrentWebview } from "@tauri-apps/api/webview";
import { useEffect, useState } from "react";
import { addFolders, attempt, libraryFromFolders } from "@/lib/actions";
import { useBrowse } from "@/stores/browse";
import { useLibraries } from "@/stores/libraries";

/** The library that folders are added to: the open one, or the only one. */
function target() {
  const libraries = useLibraries.getState().libraries ?? [];
  const { libraryId } = useBrowse.getState().scope;
  return libraries.find((library) => library.id === libraryId) ?? (libraries.length === 1 ? libraries[0] : undefined);
}

/** Folders can be dropped anywhere in the window. */
export function DropArea() {
  const [over, setOver] = useState(false);
  useEffect(() => {
    const stop = getCurrentWebview().onDragDropEvent(({ payload }) => {
      if (payload.type === "enter") setOver(payload.paths.length > 0);
      else if (payload.type === "leave") setOver(false);
      else if (payload.type === "drop") {
        setOver(false);
        if (payload.paths.length === 0) return;
        const library = target();
        void attempt(async () => {
          if (library) await addFolders(library.id, payload.paths);
          else await libraryFromFolders(payload.paths);
        });
      }
    });
    return () => void stop.then((end) => end());
  }, []);
  if (!over) return null;
  const library = target();
  return (
    <div className="pointer-events-none fixed inset-0 z-50 flex animate-fade items-center justify-center bg-ground/85">
      <div className="flex flex-col items-center gap-3 rounded-lg bg-panel px-12 py-10 shadow-[0_0_0_2px_var(--chalk),var(--shade)]">
        <FolderPlus size={36} weight="duotone" />
        <p className="text-lg font-semibold">{library ? `Add to ${library.name}` : "Make a new library"}</p>
        <p className="text-ink-2">Drop folders here. The files stay where they are.</p>
      </div>
    </div>
  );
}
