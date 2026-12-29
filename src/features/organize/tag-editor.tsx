import { X } from "@phosphor-icons/react";
import { useEffect, useId, useState, type KeyboardEvent } from "react";
import { attempt, renewMarks, showTag } from "@/lib/actions";
import { api, type TagCount } from "@/lib/api";
import { cn } from "@/lib/utils";
import { useCollections } from "@/stores/collections";
import { useDialogs } from "@/stores/dialogs";
import { useMarks } from "./collection-choices";

/** So many are offered while typing. */
const MOST_OFFERS = 7;

/** Tags that begin with what was typed, then those that have it somewhere, the common ones first. */
export function offersFor(all: TagCount[], typed: string, taken: number[]): TagCount[] {
  const text = typed.trim().toLowerCase();
  const rank = (tag: TagCount) => (tag.name.toLowerCase().startsWith(text) ? 0 : 1);
  return all
    .filter((tag) => !taken.includes(tag.id) && tag.name.toLowerCase().includes(text))
    .sort((a, b) => rank(a) - rank(b) || b.count - a.count)
    .slice(0, MOST_OFFERS);
}

/** The tags of one or many assets, to add and remove. */
export function TagEditor({ ids, focus }: { ids: number[]; focus?: boolean }) {
  const marks = useMarks(ids);
  const [all, setAll] = useState<TagCount[]>([]);
  const [text, setText] = useState("");
  const [open, setOpen] = useState(false);
  const [at, setAt] = useState(-1);
  const list = useId();
  const version = useCollections((now) => now.version);
  useEffect(() => void api.tags().then(setAll, () => {}), [version]);
  const key = ids.join();
  useEffect(() => {
    setText("");
    setOpen(false);
  }, [key]);

  const tags = marks?.tags ?? [];
  // Tags that only some of the assets have can be given to the rest.
  const taken = tags.filter((tag) => tag.count === ids.length).map((tag) => tag.id);
  const offers = offersFor(all, text, taken);
  const shown = open && offers.length > 0;

  const add = async (names: string) => {
    if (!names.trim()) return;
    if (await attempt(() => api.addTags(ids, names))) {
      setText("");
      setAt(-1);
      setOpen(false);
      await renewMarks();
    }
  };
  const remove = async (tag: TagCount) => {
    if (await attempt(() => api.removeTag(ids, tag.id))) await renewMarks();
  };
  const onKey = (event: KeyboardEvent) => {
    if (event.key === "Enter" || event.key === ",") {
      if (event.key === "Enter" || text.trim()) void add(shown && at >= 0 ? offers[at].name : text);
    } else if (event.key === "ArrowDown") {
      setOpen(true);
      setAt((now) => (offers.length ? (now + 1) % offers.length : -1));
    } else if (event.key === "ArrowUp") {
      setAt((now) => (now <= 0 ? offers.length - 1 : now - 1));
    } else if (event.key === "Escape" && (shown || text)) {
      setOpen(false);
      setText("");
    } else return;
    event.preventDefault();
  };

  return (
    <div className="flex flex-wrap gap-1">
      {tags.map((tag) => (
        <span key={tag.id} className={cn("flex h-6 max-w-full items-center rounded-md bg-hover pl-2", tag.count < ids.length && "text-ink-3")}>
          <button
            type="button"
            title={`Show all with ${tag.name}`}
            onClick={() => {
              useDialogs.getState().close();
              showTag(tag.id);
            }}
            className="min-w-0 truncate rounded-sm hover:underline hover:underline-offset-3"
          >
            {tag.name}
          </button>
          {tag.count < ids.length && <span className="data ml-1.5 shrink-0 text-xs">{tag.count} of {ids.length}</span>}
          <button type="button" aria-label={`Remove tag ${tag.name}`} onClick={() => void remove(tag)} className="ml-0.5 flex size-6 shrink-0 items-center justify-center rounded-md text-ink-3 hover:text-ink">
            <X size={10} weight="bold" />
          </button>
        </span>
      ))}
      <div className="relative min-w-24 flex-1">
        <input
          value={text}
          autoFocus={focus}
          placeholder="Add a tag"
          aria-label="Add a tag"
          // The first Escape is for the list, and only the next for the dialog around it.
          data-escape={shown || text ? "" : undefined}
          role="combobox"
          aria-expanded={shown}
          aria-controls={list}
          aria-activedescendant={shown && at >= 0 ? `${list}-${at}` : undefined}
          spellCheck={false}
          autoComplete="off"
          onChange={(event) => {
            setText(event.target.value);
            setAt(-1);
            setOpen(true);
          }}
          onClick={() => setOpen(true)}
          onBlur={() => setOpen(false)}
          onKeyDown={onKey}
          className="h-6 w-full rounded-md bg-ground px-2 text-sm text-ink shadow-[inset_0_0_0_1px_var(--line-soft)] outline-none select-text placeholder:text-ink-3 focus:shadow-[inset_0_0_0_1px_var(--ink-3)]"
        />
        {shown && (
          <ul id={list} role="listbox" aria-label="Tags" className="absolute top-full right-0 left-0 z-50 mt-1 min-w-32 rounded-lg bg-raised p-1 shadow-[0_0_0_1px_var(--line),var(--shade)]">
            {offers.map((tag, index) => (
              <li
                key={tag.id}
                id={`${list}-${index}`}
                role="option"
                aria-selected={index === at}
                // Before the field loses the focus and the list with it.
                onPointerDown={(event) => {
                  event.preventDefault();
                  void add(tag.name);
                }}
                onPointerEnter={() => setAt(index)}
                className={cn("flex h-7 items-center gap-2 rounded-md px-2", index === at && "bg-active")}
              >
                <span className="min-w-0 flex-1 truncate">{tag.name}</span>
                <span className="data text-xs text-ink-3">{tag.count}</span>
              </li>
            ))}
          </ul>
        )}
      </div>
    </div>
  );
}
