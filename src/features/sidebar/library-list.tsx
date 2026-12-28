import {
  ArrowsClockwise, ArrowsLeftRight, CaretRight, DotsThree, Eraser, Folder as FolderIcon, FolderOpen, FolderPlus,
  ListMagnifyingGlass, MapPinLine, PencilSimple, Plus, Stack, Trash, Warning,
} from "@phosphor-icons/react";
import { useEffect, useMemo, useState, type ReactNode } from "react";
import { Strata } from "@/components/strata";
import { Button } from "@/components/ui/button";
import { Menu, MenuItem, MenuLine, MenuSub, RightClickMenu } from "@/components/ui/menu";
import { Tooltip } from "@/components/ui/tooltip";
import { attempt, chooseAndAdd, moveFolder, relocate } from "@/lib/actions";
import { api, type Library, type Root } from "@/lib/api";
import { countOf, formatAgo, formatCount, lastPart } from "@/lib/format";
import { buildTree, type Folder } from "@/lib/tree";
import { cn } from "@/lib/utils";
import { useBrowse, type Scope } from "@/stores/browse";
import { useDialogs } from "@/stores/dialogs";
import { useLayout } from "@/stores/layout";
import { useLibraries } from "@/stores/libraries";

const INDENT = 14;

const isSame = (a: Scope, b: Scope) =>
  a.libraryId === b.libraryId && a.rootId === b.rootId && (a.folder ?? "") === (b.folder ?? "");

interface RowProps {
  scope: Scope;
  label: string;
  title?: string;
  icon: ReactNode;
  depth: number;
  count?: number;
  /** `undefined` if there is nothing inside. */
  open?: boolean;
  onToggle?: () => void;
  menu?: ReactNode;
  children?: ReactNode;
}

function Row({ scope, label, title, icon, depth, count, open, onToggle, menu, children }: RowProps) {
  const active = useBrowse((now) => isSame(now.scope, scope));
  const row = (
    <div
      className={cn(
        "group relative rounded-md transition-colors duration-75",
        active ? "bg-active text-ink" : "text-ink-2 hover:bg-hover hover:text-ink has-[[data-state=open]]:bg-hover",
      )}
    >
      {open !== undefined && (
        <button
          type="button"
          aria-label={open ? `Close ${label}` : `Open ${label}`}
          aria-expanded={open}
          onClick={onToggle}
          style={{ left: 2 + depth * INDENT }}
          className="absolute top-1 flex size-5 items-center justify-center rounded-sm text-ink-3 hover:text-ink"
        >
          <CaretRight size={11} weight="bold" className={cn("transition-transform duration-100", open && "rotate-90")} />
        </button>
      )}
      <button
        type="button"
        title={title}
        aria-current={active ? "true" : undefined}
        onClick={() => useBrowse.getState().enter(scope)}
        style={{ paddingLeft: 22 + depth * INDENT }}
        className="w-full rounded-md pr-2 text-left -outline-offset-2"
      >
        <span className="flex h-7 items-center gap-2">
          <span className="shrink-0">{icon}</span>
          <span className="min-w-0 flex-1 truncate font-medium">{label}</span>
          {count !== undefined && count > 0 && (
            <span className={cn("data text-xs text-ink-3", menu && "group-hover:invisible group-focus-within:invisible group-has-[[data-state=open]]:invisible")}>
              {formatCount(count)}
            </span>
          )}
        </span>
        {children}
      </button>
      {menu && (
        <Menu
          align="end"
          trigger={
            <button
              type="button"
              aria-label={`More for ${label}`}
              className="absolute top-1 right-1 flex size-5 items-center justify-center rounded-sm opacity-0 group-focus-within:opacity-100 group-hover:opacity-100 hover:bg-panel data-[state=open]:opacity-100"
            >
              <DotsThree size={16} weight="bold" />
            </button>
          }
        >
          {menu}
        </Menu>
      )}
    </div>
  );
  return menu ? <RightClickMenu trigger={row}>{menu}</RightClickMenu> : row;
}

function Subfolders({ folders, root, depth }: { folders: Folder[]; root: Root; depth: number }) {
  const [open, setOpen] = useState<Set<string>>(new Set());
  return folders.map((folder) => {
    const inside = folder.children.length > 0;
    const isOpen = open.has(folder.path);
    return (
      <div key={folder.path}>
        <Row
          scope={{ libraryId: root.libraryId, rootId: root.id, folder: folder.path }}
          label={folder.name}
          title={folder.path}
          icon={<FolderIcon size={15} />}
          depth={depth}
          count={folder.count}
          open={inside ? isOpen : undefined}
          onToggle={() => {
            const next = new Set(open);
            if (!next.delete(folder.path)) next.add(folder.path);
            setOpen(next);
          }}
        />
        {inside && isOpen && <Subfolders folders={folder.children} root={root} depth={depth + 1} />}
      </div>
    );
  });
}

function RootMenu({ root }: { root: Root }) {
  const all = useLibraries((now) => now.libraries);
  const others = (all ?? []).filter((library) => library.id !== root.libraryId);
  const { open } = useDialogs.getState();
  return (
    <>
      <MenuItem icon={<FolderOpen size={15} />} disabled={root.state === "offline"} onSelect={() => void attempt(() => api.showFolder(root.id))}>
        Open in Explorer
      </MenuItem>
      <MenuItem icon={<ArrowsClockwise size={15} />} onSelect={() => void attempt(() => api.startScan([root.id], false))}>
        Scan for changes
      </MenuItem>
      <MenuItem icon={<ListMagnifyingGlass size={15} />} onSelect={() => void attempt(() => api.startScan([root.id], true))}>
        Read all files again
      </MenuItem>
      <MenuLine />
      <MenuItem icon={<MapPinLine size={15} />} onSelect={() => void relocate(root.id)}>
        The folder has moved…
      </MenuItem>
      {others.length > 0 && (
        <MenuSub icon={<ArrowsLeftRight size={15} />} label="Move to library">
          {others.map((library) => (
            <MenuItem key={library.id} onSelect={() => void moveFolder(root.id, library.id, library.name)}>
              {library.name}
            </MenuItem>
          ))}
        </MenuSub>
      )}
      {root.problems > 0 && (
        <MenuItem icon={<Warning size={15} />} onSelect={() => open({ name: "problems", root })}>
          Show {countOf(root.problems, "problem")}…
        </MenuItem>
      )}
      {root.missing > 0 && (
        <MenuItem icon={<Eraser size={15} />} onSelect={() => open({ name: "forgetMissing", root })}>
          Forget missing assets…
        </MenuItem>
      )}
      <MenuLine />
      <MenuItem danger icon={<Trash size={15} />} onSelect={() => open({ name: "removeFolder", root })}>
        Remove from library…
      </MenuItem>
    </>
  );
}

function RootRow({ root }: { root: Root }) {
  const [open, setOpen] = useState(false);
  const [folders, setFolders] = useState<[string, number][]>([]);
  const version = useLibraries((now) => now.version);
  useEffect(() => {
    let current = true;
    void api.subfolders(root.id).then((all) => current && setFolders(all), () => {});
    return () => void (current = false);
  }, [root.id, version]);
  const tree = useMemo(() => buildTree(folders), [folders]);
  const offline = root.state === "offline";
  const scanned = root.scannedAt ? `Scanned ${formatAgo(root.scannedAt)}` : "Not scanned yet";
  return (
    <>
      <Row
        scope={{ libraryId: root.libraryId, rootId: root.id }}
        label={lastPart(root.path)}
        title={`${root.path}\n${offline ? "Cannot be reached" : scanned}`}
        icon={offline ? <Warning size={15} weight="fill" className="text-warn" /> : <FolderIcon size={15} weight="duotone" />}
        depth={1}
        count={root.assets}
        open={tree.length > 0 ? open : undefined}
        onToggle={() => setOpen(!open)}
        menu={<RootMenu root={root} />}
      />
      {open && <Subfolders folders={tree} root={root} depth={2} />}
    </>
  );
}

function LibraryRow({ library }: { library: Library }) {
  const [open, setOpen] = useState(true);
  const { open: show } = useDialogs.getState();
  const count = library.roots.reduce((all, root) => all + root.assets, 0);
  const ids = library.roots.map((root) => root.id);
  return (
    <div>
      <Row
        scope={{ libraryId: library.id }}
        label={library.name}
        title={library.name}
        icon={<Stack size={16} weight="duotone" />}
        depth={0}
        count={count}
        open={library.roots.length > 0 ? open : undefined}
        onToggle={() => setOpen(!open)}
        menu={
          <>
            <MenuItem icon={<FolderPlus size={15} />} onSelect={() => void chooseAndAdd(library.id)}>
              Add folders…
            </MenuItem>
            <MenuItem icon={<ArrowsClockwise size={15} />} disabled={ids.length === 0} onSelect={() => void attempt(() => api.startScan(ids, false))}>
              Scan for changes
            </MenuItem>
            <MenuItem icon={<PencilSimple size={15} />} onSelect={() => show({ name: "renameLibrary", library })}>
              Rename…
            </MenuItem>
            <MenuLine />
            <MenuItem danger icon={<Trash size={15} />} onSelect={() => show({ name: "removeLibrary", library })}>
              Remove library…
            </MenuItem>
          </>
        }
      >
        {count > 0 && (
          <span className="block pb-2">
            <Strata kinds={library.kinds} className="h-[3px]" />
          </span>
        )}
      </Row>
      {open && library.roots.map((root) => <RootRow key={root.id} root={root} />)}
      {library.roots.length === 0 && (
        <button
          type="button"
          onClick={() => void chooseAndAdd(library.id)}
          style={{ marginLeft: 22 }}
          className="flex h-7 items-center gap-2 rounded-md px-1 font-medium text-ink-3 hover:text-ink"
        >
          <FolderPlus size={15} />
          Add folders…
        </button>
      )}
    </div>
  );
}

export function LibraryList({ open }: { open: boolean }) {
  const libraries = useLibraries((now) => now.libraries);
  if (!open) {
    return (
      <div className="mt-3 -mr-1 border-t pt-3">
        <Tooltip side="right" text="Show libraries">
          <Button variant="ghost" size="icon" aria-label="Show libraries" onClick={useLayout.getState().toggleSidebar} className="w-full">
            <Stack size={16} weight="duotone" />
          </Button>
        </Tooltip>
      </div>
    );
  }
  return (
    <section aria-label="Libraries" className="mt-4">
      <div className="flex h-7 items-center pl-2">
        <h2 className="flex-1 text-sm font-semibold text-ink">Libraries</h2>
        <Tooltip text="New library">
          <Button variant="ghost" size="icon" aria-label="New library" onClick={() => useDialogs.getState().open({ name: "newLibrary" })}>
            <Plus size={15} />
          </Button>
        </Tooltip>
      </div>
      <div className="mt-1 flex flex-col gap-px">
        {libraries && libraries.length > 1 && (
          <Row scope={{}} label="All libraries" icon={<Stack size={16} />} depth={0} />
        )}
        {libraries?.map((library) => <LibraryRow key={library.id} library={library} />)}
      </div>
    </section>
  );
}
