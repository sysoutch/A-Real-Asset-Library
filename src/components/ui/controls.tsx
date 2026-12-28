import { Slider as SliderBase, Switch as SwitchBase, ToggleGroup } from "radix-ui";
import type { ComponentProps, ReactNode } from "react";
import { cn } from "@/lib/utils";

export function Input({ className, ...props }: ComponentProps<"input">) {
  return (
    <input
      spellCheck={false}
      autoComplete="off"
      className={cn(
        "h-8 w-full min-w-0 rounded-md bg-ground px-2.5 text-sm text-ink shadow-[inset_0_0_0_1px_var(--line)] outline-none select-text placeholder:text-ink-3 focus:shadow-[inset_0_0_0_1px_var(--ink-3)]",
        className,
      )}
      {...props}
    />
  );
}

interface SliderProps {
  value: number;
  min: number;
  max: number;
  step?: number;
  label: string;
  className?: string;
  onChange: (value: number) => void;
}

export function Slider({ value, min, max, step = 4, label, className, onChange }: SliderProps) {
  return (
    <SliderBase.Root
      value={[value]}
      min={min}
      max={max}
      step={step}
      onValueChange={([next]) => onChange(next)}
      className={cn("relative flex h-7 w-24 touch-none items-center", className)}
    >
      <SliderBase.Track className="relative h-[3px] flex-1 rounded-full bg-active">
        <SliderBase.Range className="absolute h-full rounded-full bg-ink-3" />
      </SliderBase.Track>
      <SliderBase.Thumb aria-label={label} className="block size-3 rounded-full bg-chalk shadow-[0_1px_3px_rgb(0_0_0/0.4)]" />
    </SliderBase.Root>
  );
}

export function Switch({ checked, onChange, id }: { checked: boolean; onChange: (on: boolean) => void; id: string }) {
  return (
    <SwitchBase.Root
      id={id}
      checked={checked}
      onCheckedChange={onChange}
      className="flex h-5 w-9 shrink-0 items-center rounded-full bg-active px-0.5 transition-colors data-[state=checked]:bg-chalk"
    >
      <SwitchBase.Thumb className="size-4 rounded-full bg-ink-2 transition-transform data-[state=checked]:translate-x-4 data-[state=checked]:bg-on-chalk" />
    </SwitchBase.Root>
  );
}

interface ChoiceProps<T extends string> {
  value: T;
  options: { value: T; label: string; icon?: ReactNode }[];
  label: string;
  /** Shows only the icons. */
  compact?: boolean;
  onChange: (value: T) => void;
}

/** One of a few, all of them visible. */
export function Choice<T extends string>({ value, options, label, compact, onChange }: ChoiceProps<T>) {
  return (
    <ToggleGroup.Root
      type="single"
      value={value}
      aria-label={label}
      onValueChange={(next) => next && onChange(next as T)}
      className="flex h-7 shrink-0 gap-0.5 rounded-md bg-ground p-0.5"
    >
      {options.map((option) => (
        <ToggleGroup.Item
          key={option.value}
          value={option.value}
          aria-label={option.label}
          title={compact ? option.label : undefined}
          className={cn(
            "flex h-6 items-center gap-1.5 rounded-sm text-sm text-ink-3 transition-colors hover:text-ink data-[state=on]:bg-active data-[state=on]:text-ink",
            compact ? "w-6 justify-center" : "px-2.5",
          )}
        >
          {option.icon}
          {!compact && option.label}
        </ToggleGroup.Item>
      ))}
    </ToggleGroup.Root>
  );
}
