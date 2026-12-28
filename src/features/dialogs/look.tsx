import { CaretLeft, CaretRight, X } from "@phosphor-icons/react";
import { Dialog as Base } from "radix-ui";
import { useEffect } from "react";
import { Picture } from "@/components/picture";
import { Button } from "@/components/ui/button";
import { formatPixels } from "@/lib/format";
import { useBrowse, useRows } from "@/stores/browse";
import { useDialogs } from "@/stores/dialogs";

/** One picture as large as the window, with the ones before and after it a key away. */
export function Look({ id }: { id: number }) {
  const ids = useBrowse((now) => now.ids) ?? [];
  const asset = useRows((now) => now.rows.get(id));
  const { open, close } = useDialogs.getState();
  const at = ids.indexOf(id);

  useEffect(() => {
    const near = [id, ids[at - 1], ids[at + 1]].filter((one) => one !== undefined);
    useRows.getState().want(near);
  }, [id, ids, at]);

  const go = (step: number) => {
    const next = ids[at + step];
    if (at < 0 || next === undefined) return;
    useBrowse.getState().select(next);
    open({ name: "look", id: next });
  };

  return (
    <Base.Root open onOpenChange={(open) => !open && close()}>
      <Base.Portal>
        <Base.Overlay className="fixed inset-0 z-40 animate-fade bg-ground" />
        <Base.Content
          aria-describedby={undefined}
          onKeyDown={(event) => {
            if (event.key === "ArrowLeft") go(-1);
            else if (event.key === "ArrowRight") go(1);
            else if (event.key === " ") close();
            else return;
            event.preventDefault();
          }}
          // The keys work anywhere in here, so no button has to look chosen.
          onOpenAutoFocus={(event) => {
            event.preventDefault();
            (event.currentTarget as HTMLElement).focus();
          }}
          onCloseAutoFocus={(event) => {
            event.preventDefault();
            document.getElementById("assets")?.focus();
          }}
          className="fixed inset-0 z-40 flex animate-fade flex-col outline-none"
        >
          <header className="flex h-11 shrink-0 items-center gap-3 pr-2 pl-5">
            <Base.Title className="min-w-0 truncate text-base font-semibold">{asset?.name ?? "Asset"}</Base.Title>
            <span className="data shrink-0 text-ink-3">{asset?.formatLabel}</span>
            <span className="data shrink-0 text-ink-3">{asset && formatPixels(asset.width, asset.height)}</span>
            <div className="flex-1" />
            <Button variant="ghost" size="icon" aria-label="Previous" disabled={at <= 0} onClick={() => go(-1)}><CaretLeft size={16} /></Button>
            <Button variant="ghost" size="icon" aria-label="Next" disabled={at < 0 || at >= ids.length - 1} onClick={() => go(1)}><CaretRight size={16} /></Button>
            <Base.Close asChild><Button variant="ghost" size="icon" aria-label="Close"><X size={16} /></Button></Base.Close>
          </header>
          <div className="flex min-h-0 flex-1 items-center justify-center p-6 pt-2">
            {asset && (
              <div
                className="max-h-full max-w-full overflow-hidden"
                style={asset.width && asset.height ? { aspectRatio: `${asset.width} / ${asset.height}`, height: `min(100%, ${Math.max(asset.height, 256)}px)` } : { width: "100%", height: "100%" }}
              >
                <Picture key={id} asset={asset} side={1280} icon={120} />
              </div>
            )}
          </div>
        </Base.Content>
      </Base.Portal>
    </Base.Root>
  );
}
