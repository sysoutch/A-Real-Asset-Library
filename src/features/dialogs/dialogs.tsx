import { useDialogs } from "@/stores/dialogs";
import { ForgetMissing, NewLibrary, Problems, RemoveFolder, RemoveLibrary, RenameLibrary } from "./library-dialogs";
import { Combine } from "./combine";
import { Look } from "./look";
import { Settings } from "./settings";

export function Dialogs() {
  const dialog = useDialogs((now) => now.dialog);
  switch (dialog?.name) {
    case "newLibrary": return <NewLibrary folders={dialog.folders} />;
    case "renameLibrary": return <RenameLibrary library={dialog.library} />;
    case "removeLibrary": return <RemoveLibrary library={dialog.library} />;
    case "removeFolder": return <RemoveFolder root={dialog.root} />;
    case "forgetMissing": return <ForgetMissing root={dialog.root} />;
    case "problems": return <Problems root={dialog.root} />;
    case "settings": return <Settings />;
    case "look": return <Look id={dialog.id} />;
    case "combine": return <Combine ids={dialog.ids} first={dialog.first} />;
    default: return null;
  }
}
