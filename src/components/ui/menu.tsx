/** Menus of buttons and of the right mouse button look and work the same. */
import { CaretRight, Check } from "@phosphor-icons/react";
import { ContextMenu as Context, DropdownMenu as Dropdown } from "radix-ui";
import { createContext, use, type ComponentProps, type ReactNode } from "react";
import { cn } from "@/lib/utils";

const PANEL =
  "z-50 max-h-[min(var(--radix-popper-available-height),480px)] min-w-48 max-w-80 animate-pop overflow-y-auto rounded-lg bg-raised p-1 text-sm text-ink shadow-[0_0_0_1px_var(--line),var(--shade)] outline-none";
const ITEM =
  "relative flex h-7 items-center gap-2 rounded-md px-2 outline-none data-[disabled]:opacity-45 data-[highlighted]:bg-active data-[state=open]:bg-active [&>svg]:shrink-0 [&>svg]:text-ink-2";

/** Lets one item work in both sorts of menu. */
const Sort = createContext<typeof Dropdown | typeof Context>(Dropdown);

interface MenuProps {
  trigger: ReactNode;
  children: ReactNode;
  align?: "start" | "center" | "end";
  onOpenChange?: (open: boolean) => void;
}

export function Menu({ trigger, children, align = "start", onOpenChange }: MenuProps) {
  return (
    <Sort value={Dropdown}>
      <Dropdown.Root modal={false} onOpenChange={onOpenChange}>
        <Dropdown.Trigger asChild>{trigger}</Dropdown.Trigger>
        <Dropdown.Portal>
          <Dropdown.Content
            align={align}
            sideOffset={4}
            collisionPadding={8}
            className={cn(PANEL, "origin-(--radix-dropdown-menu-content-transform-origin)")}
          >
            {children}
          </Dropdown.Content>
        </Dropdown.Portal>
      </Dropdown.Root>
    </Sort>
  );
}

export function RightClickMenu({ trigger, children, onOpenChange }: MenuProps) {
  return (
    <Sort value={Context}>
      <Context.Root modal={false} onOpenChange={onOpenChange}>
        <Context.Trigger asChild>{trigger}</Context.Trigger>
        <Context.Portal>
          <Context.Content
            collisionPadding={8}
            className={cn(PANEL, "origin-(--radix-context-menu-content-transform-origin)")}
          >
            {children}
          </Context.Content>
        </Context.Portal>
      </Context.Root>
    </Sort>
  );
}

interface ItemProps {
  icon?: ReactNode;
  children: ReactNode;
  keys?: string;
  danger?: boolean;
  disabled?: boolean;
  onSelect: () => void;
}

export function MenuItem({ icon, children, keys, danger, disabled, onSelect }: ItemProps) {
  const Base = use(Sort) as typeof Dropdown;
  return (
    <Base.Item disabled={disabled} onSelect={onSelect} className={cn(ITEM, danger && "text-danger [&>svg]:text-danger")}>
      {icon}
      <span className="min-w-0 flex-1 truncate">{children}</span>
      {keys && <span className="pl-4 text-xs text-ink-3">{keys}</span>}
    </Base.Item>
  );
}

interface CheckProps {
  checked: boolean;
  icon?: ReactNode;
  children: ReactNode;
  /** Something small at the end, such as a number. */
  end?: ReactNode;
  /** The menu stays open, to choose several. */
  stay?: boolean;
  onSelect: () => void;
}

export function MenuCheck({ checked, icon, children, end, stay, onSelect }: CheckProps) {
  const Base = use(Sort) as typeof Dropdown;
  return (
    <Base.CheckboxItem
      checked={checked}
      onSelect={(event) => {
        if (stay) event.preventDefault();
        onSelect();
      }}
      className={ITEM}
    >
      <span className="flex size-4 items-center justify-center">{checked && <Check weight="bold" size={13} />}</span>
      {icon}
      <span className="min-w-0 flex-1 truncate">{children}</span>
      {end !== undefined && <span className="data pl-4 text-xs text-ink-3">{end}</span>}
    </Base.CheckboxItem>
  );
}

export function MenuSub({ icon, label, children }: { icon?: ReactNode; label: string; children: ReactNode }) {
  const Base = use(Sort) as typeof Dropdown;
  return (
    <Base.Sub>
      <Base.SubTrigger className={ITEM}>
        {icon}
        <span className="min-w-0 flex-1 truncate">{label}</span>
        <CaretRight size={12} />
      </Base.SubTrigger>
      <Base.Portal>
        <Base.SubContent sideOffset={2} collisionPadding={8} className={cn(PANEL, "min-w-40")}>
          {children}
        </Base.SubContent>
      </Base.Portal>
    </Base.Sub>
  );
}

export function MenuLine() {
  const Base = use(Sort) as typeof Dropdown;
  return <Base.Separator className="mx-2 my-1 h-px bg-line" />;
}

export function MenuTitle({ className, ...props }: ComponentProps<"div">) {
  return <div className={cn("px-2 pt-1.5 pb-1 text-xs text-ink-3", className)} {...props} />;
}
