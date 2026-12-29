import { X } from "@phosphor-icons/react";
import { Dialog as Base } from "radix-ui";
import type { ReactNode } from "react";
import { cn } from "@/lib/utils";
import { Button } from "./button";

interface Props {
  title: string;
  /** One or two sentences below the title. */
  about?: ReactNode;
  children?: ReactNode;
  /** Buttons at the bottom, the main one last. */
  actions?: ReactNode;
  className?: string;
  /** Something is being done that cannot be stopped, so it stays open until then. */
  locked?: boolean;
  onClose: () => void;
}

export function Dialog({ title, about, children, actions, className, locked = false, onClose }: Props) {
  return (
    <Base.Root open onOpenChange={(open) => !open && !locked && onClose()}>
      <Base.Portal>
        <Base.Overlay className="fixed inset-0 z-40 animate-fade bg-black/55" />
        <Base.Content
          {...(about ? {} : { "aria-describedby": undefined })}
          // Fields with a use of their own for Escape say so.
          onEscapeKeyDown={(event) => {
            if (event.target instanceof Element && event.target.closest("[data-escape]")) event.preventDefault();
          }}
          className={cn(
            "fixed top-1/2 left-1/2 z-40 flex max-h-[calc(100vh-48px)] w-[min(460px,calc(100vw-32px))] -translate-1/2 animate-pop flex-col rounded-lg bg-panel shadow-[0_0_0_1px_var(--line),var(--shade)] outline-none",
            className,
          )}
        >
          <header className="flex items-start gap-3 px-5 pt-4">
            <div className="min-w-0 flex-1">
              <Base.Title className="text-lg font-semibold break-words">{title}</Base.Title>
              {about && <Base.Description className="mt-1 break-words text-ink-2">{about}</Base.Description>}
            </div>
            <Base.Close asChild>
              <Button variant="ghost" size="icon" aria-label="Close" disabled={locked} className="-mr-2">
                <X size={15} />
              </Button>
            </Base.Close>
          </header>
          {children && <div className="min-h-0 flex-1 overflow-y-auto px-5 pt-4 pb-1">{children}</div>}
          {actions && <footer className="flex justify-end gap-2 px-5 pt-4 pb-5">{actions}</footer>}
          {!actions && <div className="h-4 shrink-0" />}
        </Base.Content>
      </Base.Portal>
    </Base.Root>
  );
}
