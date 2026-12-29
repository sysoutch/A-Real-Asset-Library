/**
 * Dragging assets onto collections. The window takes files that are dropped on it from
 * outside, and Windows gives a webview only one of both, so this follows the pointer itself.
 */
import { create } from "zustand";
import { Picture } from "@/components/picture";
import { addToCollection, setFavorite } from "@/lib/actions";
import { countOf } from "@/lib/format";
import { useBrowse, useRows } from "@/stores/browse";
import { useCollections } from "@/stores/collections";

/** Pixels until a press is a drag and no click. */
const STARTS = 6;
/** Near the edge of the sidebar it scrolls, faster the nearer. */
const EDGE = 36;

/** An element with `data-drop` takes assets: the id of a collection, or this. */
export const DROP_FAVORITES = "favorites";

interface Drag {
  ids: number[];
  x: number;
  y: number;
  /** What `data-drop` says below the pointer. */
  over: string | null;
}

export const useDrag = create<{ drag: Drag | null }>()(() => ({ drag: null }));

function drop({ ids, over }: Drag) {
  if (over === DROP_FAVORITES) return void setFavorite(ids, true);
  const collection = useCollections.getState().collections?.find((one) => String(one.id) === over);
  if (collection) void addToCollection(collection, ids);
}

function scrollNear(x: number, y: number) {
  const box = document.querySelector<HTMLElement>("[data-drop-scroll]");
  const place = box?.getBoundingClientRect();
  if (!box || !place || x > place.right) return;
  if (y < place.top + EDGE) box.scrollBy(0, (y - place.top - EDGE) / 3);
  else if (y > place.bottom - EDGE) box.scrollBy(0, (y - place.bottom + EDGE) / 3);
}

/** Call this when the button goes down on an asset. */
export function beginDrag(id: number, start: { clientX: number; clientY: number }) {
  const set = (drag: Drag | null) => useDrag.setState({ drag });
  let timer: number | undefined;
  const move = (event: PointerEvent) => {
    const { clientX: x, clientY: y } = event;
    let { drag } = useDrag.getState();
    if (!drag) {
      if (Math.hypot(x - start.clientX, y - start.clientY) < STARTS) return;
      const { selected, select } = useBrowse.getState();
      if (!selected.has(id)) select(id);
      drag = { ids: [...useBrowse.getState().selected], x, y, over: null };
      document.body.classList.add("dragging");
      timer = window.setInterval(() => {
        const now = useDrag.getState().drag;
        if (now) scrollNear(now.x, now.y);
      }, 16);
    }
    const over = document.elementFromPoint(x, y)?.closest<HTMLElement>("[data-drop]")?.dataset.drop ?? null;
    set({ ...drag, x, y, over });
  };
  const end = () => {
    window.removeEventListener("pointermove", move);
    window.removeEventListener("pointerup", up);
    window.removeEventListener("pointercancel", end);
    window.removeEventListener("blur", end);
    window.removeEventListener("keydown", key, true);
    clearInterval(timer);
    document.body.classList.remove("dragging");
    set(null);
  };
  const up = () => {
    const { drag } = useDrag.getState();
    end();
    if (!drag) return;
    // Letting go is no click on what is below.
    const swallow = (event: MouseEvent) => event.stopPropagation();
    window.addEventListener("click", swallow, { capture: true, once: true });
    setTimeout(() => window.removeEventListener("click", swallow, true), 0);
    drop(drag);
  };
  const key = (event: KeyboardEvent) => {
    if (event.key !== "Escape" || !useDrag.getState().drag) return;
    event.stopPropagation();
    end();
  };
  window.addEventListener("pointermove", move);
  window.addEventListener("pointerup", up);
  window.addEventListener("pointercancel", end);
  window.addEventListener("blur", end);
  window.addEventListener("keydown", key, true);
}

/** What hangs on the pointer. */
export function DragGhost() {
  const drag = useDrag((now) => now.drag);
  const first = useRows((now) => (drag ? now.rows.get(drag.ids[0]) : undefined));
  const target = useCollections((now) => now.collections?.find((one) => String(one.id) === drag?.over)?.name);
  if (!drag) return null;
  const many = drag.ids.length > 1;
  const where = drag.over === DROP_FAVORITES ? "Favorites" : target;
  return (
    <div
      aria-hidden
      style={{ transform: `translate(${drag.x + 14}px, ${drag.y + 10}px)` }}
      className="pointer-events-none fixed top-0 left-0 z-50 flex max-w-64 items-center gap-2.5 rounded-lg bg-raised p-1.5 pr-3 shadow-[0_0_0_1px_var(--line),var(--shade)]"
    >
      <div className="size-9 shrink-0 overflow-hidden rounded-sm bg-mat">{first && <Picture asset={first} side={320} icon={18} />}</div>
      <div className="min-w-0">
        <p className="data truncate font-medium">{many ? countOf(drag.ids.length, "asset") : first?.name}</p>
        <p className="truncate text-xs text-ink-3">{where ? `Add to ${where}` : "Drop on a collection"}</p>
      </div>
    </div>
  );
}
