import { Popover as Base } from "radix-ui";
import type { ReactNode } from "react";
import { cn } from "@/lib/utils";

interface Props {
  trigger: ReactNode;
  children: ReactNode;
  label: string;
  align?: "start" | "center" | "end";
  className?: string;
}

/** A small panel next to the button that opens it, for more than a menu can hold. */
export function Popover({ trigger, children, label, align = "start", className }: Props) {
  return (
    <Base.Root>
      <Base.Trigger asChild>{trigger}</Base.Trigger>
      <Base.Portal>
        <Base.Content
          aria-label={label}
          align={align}
          sideOffset={4}
          collisionPadding={8}
          onOpenAutoFocus={(event) => {
            // The first of many choices should not look chosen.
            event.preventDefault();
            (event.currentTarget as HTMLElement).focus();
          }}
          className={cn(
            "z-50 max-h-[var(--radix-popover-content-available-height)] origin-(--radix-popover-content-transform-origin) animate-pop overflow-y-auto rounded-lg bg-raised text-sm text-ink shadow-[0_0_0_1px_var(--line),var(--shade)] outline-none",
            className,
          )}
        >
          {children}
        </Base.Content>
      </Base.Portal>
    </Base.Root>
  );
}
