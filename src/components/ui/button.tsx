import { cva, type VariantProps } from "class-variance-authority";
import { Slot } from "radix-ui";
import type { ComponentProps } from "react";
import { cn } from "@/lib/utils";

const button = cva(
  "inline-flex shrink-0 items-center justify-center gap-1.5 rounded-md text-sm font-medium whitespace-nowrap transition-colors duration-100 disabled:pointer-events-none disabled:opacity-45 [&_svg]:shrink-0",
  {
    variants: {
      variant: {
        primary: "bg-chalk text-on-chalk hover:bg-chalk/88 active:bg-chalk/78",
        secondary: "bg-raised text-ink shadow-[inset_0_0_0_1px_var(--line)] hover:bg-hover active:bg-active",
        ghost: "text-ink-2 hover:bg-hover hover:text-ink active:bg-active aria-pressed:bg-active aria-pressed:text-ink data-[state=open]:bg-active data-[state=open]:text-ink",
        danger: "bg-danger text-ground hover:bg-danger/88 active:bg-danger/78",
      },
      size: {
        md: "h-8 px-3",
        sm: "h-7 px-2",
        icon: "size-7",
      },
    },
    defaultVariants: { variant: "secondary", size: "md" },
  },
);

type Props = ComponentProps<"button"> & VariantProps<typeof button> & { asChild?: boolean };

export function Button({ className, variant, size, asChild, type = "button", ...props }: Props) {
  const Part = asChild ? Slot.Root : "button";
  return <Part type={type} className={cn(button({ variant, size }), className)} {...props} />;
}
