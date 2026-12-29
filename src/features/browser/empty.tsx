import { CircleNotch, FolderPlus } from "@phosphor-icons/react";
import type { ReactNode } from "react";
import { Button } from "@/components/ui/button";
import { chooseAndAdd, attempt, libraryFromFolders, pickFolders } from "@/lib/actions";
import type { Kind } from "@/lib/api";
import { colorOf, KIND_INFO } from "@/lib/kinds";
import { hasFilters, useBrowse } from "@/stores/browse";
import { useCollections } from "@/stores/collections";
import { useLibraries } from "@/stores/libraries";

/** Layers of stone, wide ones above. */
const LAYERS: [Kind, number][] = [["model", 100], ["texture", 82], ["material", 91], ["hdri", 60], ["scene", 74]];

function Page({ title, children, action, art }: { title: string; children: ReactNode; action?: ReactNode; art?: ReactNode }) {
  return (
    <div className="flex min-h-0 flex-1 items-center justify-center overflow-y-auto p-8">
      <div className="max-w-[420px] pb-16">
        {art}
        <h2 className="text-lg font-semibold">{title}</h2>
        <p className="mt-1 text-base text-ink-2">{children}</p>
        {action && <div className="mt-5 flex gap-2">{action}</div>}
      </div>
    </div>
  );
}

function Welcome() {
  return (
    <Page
      title="Add a folder with your assets"
      art={
        <div aria-hidden className="mb-8 flex flex-col gap-1.5">
          {LAYERS.map(([kind, width]) => (
            <div key={kind} style={{ width: `${width}%`, background: colorOf(kind) }} className="h-4 rounded-sm" />
          ))}
        </div>
      }
      action={
        <Button variant="primary" onClick={() => void attempt(async () => libraryFromFolders(await pickFolders("Choose folders with assets")))}>
          <FolderPlus size={16} />
          Choose folders
        </Button>
      }
    >
      The app finds the models, textures, HDRIs and sounds in it, and in all folders inside. Your files stay where they
      are, and are never changed. You can also drop folders here.
    </Page>
  );
}

/** What to say, and do, when there is nothing to show. */
export function Empty({ first }: { first: boolean }) {
  const view = useBrowse((now) => now.view);
  const scope = useBrowse((now) => now.scope);
  const text = useBrowse((now) => now.text);
  const error = useBrowse((now) => now.error);
  const filtered = useBrowse(hasFilters);
  const collection = useCollections((now) => now.collections?.find((one) => one.id === scope.collectionId));
  const libraries = useLibraries((now) => now.libraries);
  const scanning = useLibraries((now) => now.scan.current !== null);
  if (first) return <Welcome />;
  if (error) {
    return (
      <Page title="The assets could not be loaded" action={<Button onClick={() => void useBrowse.getState().refresh()}>Try again</Button>}>
        {error}
      </Page>
    );
  }
  if (filtered) {
    return (
      <Page
        title={text ? `Nothing found for “${text}”` : "Nothing fits these filters"}
        action={<Button onClick={() => useBrowse.getState().clearFilters()}>Clear search and filters</Button>}
      >
        {text ? "Try fewer or shorter words. Every word has to be in the name, the folder, the format, a tag or the note." : "Take one away to see more."}
      </Page>
    );
  }
  if (collection && (view === "all" || collection.assets === 0)) {
    return (
      <Page
        title={`Nothing in ${collection.name} yet`}
        action={<Button onClick={() => { useBrowse.getState().enter({}); useBrowse.getState().show("all"); }}>Show all assets</Button>}
      >
        Drag assets onto it in the sidebar, or right-click them and choose “Collections”. The files stay where they are.
      </Page>
    );
  }
  if (scanning && view === "all") {
    return (
      <Page title="Looking through your folders" art={<CircleNotch size={28} className="mb-4 animate-spin text-ink-3" />}>
        Assets show up as soon as a folder is done.
      </Page>
    );
  }
  if (view === "broken") return <Page title="Everything is in place">No asset is missing or damaged, and none needs a file that is missing.</Page>;
  if (view === "favorites") return <Page title="No favorites here">Point at an asset and click its star, or select assets and press F.</Page>;
  if (view === "copies") return <Page title="No duplicates">Files with the same content show up here, also if their names differ.</Page>;
  if (view === "recent") return <Page title="Nothing new">What you add shows up here for two weeks.</Page>;
  const library = libraries?.find((library) => library.id === scope.libraryId);
  const add = library ?? (libraries?.length === 1 ? libraries[0] : undefined);
  const button = add && (
    <Button onClick={() => void chooseAndAdd(add.id)}>
      <FolderPlus size={16} />
      Add folders to {add.name}
    </Button>
  );
  if (view === "all") return <Page title="No assets here yet" action={button}>The app shows what is in the folders of a library.</Page>;
  if (view === "material") {
    return (
      <Page title="No materials here">
        The app puts textures together when their names say what they are for, such as brick_color.png and
        brick_normal.png. For others, select the textures, right-click, and choose “Combine into a material”.
      </Page>
    );
  }
  return (
    <Page title={`No ${KIND_INFO[view].many === "Audio" ? "audio" : KIND_INFO[view].many} here`} action={button}>
      If something has the wrong category, right-click it and choose another.
    </Page>
  );
}
