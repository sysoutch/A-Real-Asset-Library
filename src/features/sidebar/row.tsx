import { CaretRight, DotsThree } from "@phosphor-icons/react";
import type { ReactNode } from "react";
import { Menu, RightClickMenu } from "@/components/ui/menu";
import { useDrag } from "@/features/browser/drag";
import { formatCount } from "@/lib/format";
import { cn } from "@/lib/utils";
import { useBrowse, type Scope } from "@/stores/browse";

const INDENT = 14;

const isSame = (a: Scope, b: Scope) =>
  a.collectionId === b.collectionId && a.libraryId === b.libraryId && a.rootId === b.rootId && (a.folder ?? "") === (b.folder ?? "");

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
  /** Assets can be dropped on it. This is what `data-drop` says. */
  drop?: string;
  children?: ReactNode;
}

/** One line of a tree in the sidebar. */
export function Row({ scope, label, title, icon, depth, count, open, onToggle, menu, drop, children }: RowProps) {
  const active = useBrowse((now) => isSame(now.scope, scope));
  const over = useDrag((now) => drop !== undefined && now.drag?.over === drop);
  const row = (
    <div
      data-drop={drop}
      className={cn(
        "group relative rounded-md transition-colors duration-75",
        active ? "bg-active text-ink" : "text-ink-2 hover:bg-hover hover:text-ink has-[[data-state=open]]:bg-hover",
        over && "bg-active text-ink shadow-[inset_0_0_0_2px_var(--chalk)]",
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
