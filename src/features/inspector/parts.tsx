import type { ReactNode } from "react";

export function Facts({ children }: { children: ReactNode }) {
  return <dl className="grid grid-cols-[minmax(72px,auto)_1fr] gap-x-4 gap-y-1.5">{children}</dl>;
}

export function Fact({ label, children }: { label: string; children: ReactNode }) {
  if (children === null || children === undefined) return null;
  return (
    <>
      <dt className="text-ink-3">{label}</dt>
      <dd className="data min-w-0 break-words text-ink select-text">{children}</dd>
    </>
  );
}

export function Section({ title, end, children }: { title: string; end?: ReactNode; children: ReactNode }) {
  return (
    <section className="border-t px-4 pt-3 pb-4">
      <div className="mb-2 flex min-h-[18px] items-center justify-between gap-2">
        <h3 className="font-semibold">{title}</h3>
        {end && <span className="data text-xs text-ink-3">{end}</span>}
      </div>
      {children}
    </section>
  );
}
