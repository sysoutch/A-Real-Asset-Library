import { useRef } from "react";
import { clamp, cn } from "@/lib/utils";

interface Props {
  /** Which side of the panel the handle is on. */
  side: "left" | "right";
  width: number;
  least: number;
  most: number;
  usual: number;
  label: string;
  onChange: (width: number) => void;
}

/** The edge of a panel. Drag it, use the arrow keys, or double-click for the usual width. */
export function Resizer({ side, width, least, most, usual, label, onChange }: Props) {
  const start = useRef<{ x: number; width: number } | null>(null);
  const direction = side === "right" ? 1 : -1;
  const change = (to: number) => onChange(Math.round(clamp(to, least, most)));
  return (
    <div
      role="separator"
      aria-orientation="vertical"
      aria-label={label}
      aria-valuenow={width}
      aria-valuemin={least}
      aria-valuemax={most}
      tabIndex={0}
      onPointerDown={(event) => {
        event.currentTarget.setPointerCapture(event.pointerId);
        start.current = { x: event.clientX, width };
      }}
      onPointerMove={(event) => {
        if (start.current) change(start.current.width + (event.clientX - start.current.x) * direction);
      }}
      onLostPointerCapture={() => (start.current = null)}
      onDoubleClick={() => onChange(usual)}
      onKeyDown={(event) => {
        const step = event.key === "ArrowRight" ? 16 : event.key === "ArrowLeft" ? -16 : 0;
        if (step) {
          change(width + step * direction);
          event.stopPropagation();
        }
      }}
      className={cn(
        "absolute inset-y-0 z-10 w-[7px] cursor-col-resize outline-none after:absolute after:inset-y-0 after:left-[3px] after:w-px after:transition-colors hover:after:bg-ink-3 focus-visible:after:bg-chalk active:after:bg-chalk",
        side === "right" ? "-right-[3px]" : "-left-[4px]",
      )}
    />
  );
}
