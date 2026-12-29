import { useDialogs } from "@/stores/dialogs";
import { ForgetMissing, NewLibrary, Problems, RemoveFolder, RemoveLibrary, RenameLibrary } from "./library-dialogs";
import { Combine } from "./combine";
import { NewCollection, RemoveCollection, RenameCollection } from "./collection-dialogs";
import { Export } from "./export";
import { EditTags, ManageTags } from "./tag-dialogs";
import { Look } from "./look";
import { Settings } from "./settings";
import { Connect, Disconnect } from "@/features/programs/connect";
import { History } from "@/features/programs/history";
import { Import } from "@/features/programs/import";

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
    case "newCollection": return <NewCollection project={dialog.project} parent={dialog.parent} assets={dialog.assets} />;
    case "renameCollection": return <RenameCollection collection={dialog.collection} />;
    case "removeCollection": return <RemoveCollection collection={dialog.collection} />;
    case "tags": return <EditTags ids={dialog.ids} />;
    case "manageTags": return <ManageTags />;
    case "export": return <Export ids={dialog.ids} first={dialog.first} />;
    case "connect": return <Connect collection={dialog.collection} ids={dialog.ids} />;
    case "disconnect": return <Disconnect connection={dialog.connection} />;
    case "import": return <Import key={dialog.connection.id} connection={dialog.connection} ids={dialog.ids} />;
    case "history": return <History connection={dialog.connection} />;
    default: return null;
  }
}
