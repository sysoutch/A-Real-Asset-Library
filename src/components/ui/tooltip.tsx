import { Tooltip as Base } from "radix-ui";
import type { ReactElement } from "react";

export const TooltipProvider = Base.Provider;

interface Props {
  text: string;
  /** A key that does the same, such as "Ctrl F". */
  keys?: string;
  side?: "top" | "right" | "bottom" | "left";
  children: ReactElement;
}

export function Tooltip({ text, keys, side = "bottom", children }: Props) {
  return (
    <Base.Root>
      <Base.Trigger asChild>{children}</Base.Trigger>
      <Base.Portal>
        <Base.Content
          side={side}
          sideOffset={6}
          collisionPadding={8}
          className="z-50 flex max-w-80 animate-fade items-center gap-2 rounded-md bg-chalk px-2 py-1 text-xs font-medium text-on-chalk shadow-float"
        >
          <span className="break-words">{text}</span>
          {keys && <span className="opacity-60">{keys}</span>}
        </Base.Content>
      </Base.Portal>
    </Base.Root>
  );
}
