import { useEffect, useRef, useState } from "react";
import { attempt } from "@/lib/actions";

/** Long enough not to save each letter. */
const PAUSE = 700;

interface Props {
  text: string;
  label: string;
  placeholder: string;
  save: (text: string) => Promise<unknown>;
}

/** A note that saves itself. Give it the id of what it is about as `key`. */
export function Note({ text: stored, label, placeholder, save }: Props) {
  const [text, setText] = useState(stored);
  const latest = useRef({ text: stored, saved: stored, save });
  latest.current.save = save;
  const timer = useRef<number>(undefined);

  const flush = () => {
    clearTimeout(timer.current);
    const now = latest.current;
    if (now.text === now.saved) return;
    now.saved = now.text;
    void attempt(() => now.save(now.text));
  };
  // What was typed last is saved, too, when another asset is chosen.
  useEffect(() => flush, []);

  return (
    <textarea
      value={text}
      rows={1}
      maxLength={10_000}
      aria-label={label}
      placeholder={placeholder}
      onChange={(event) => {
        setText(event.target.value);
        latest.current.text = event.target.value;
        clearTimeout(timer.current);
        timer.current = window.setTimeout(flush, PAUSE);
      }}
      onBlur={flush}
      onKeyDown={(event) => {
        if (event.key !== "Escape") return;
        event.currentTarget.blur();
        event.stopPropagation();
      }}
      className="field-sizing-content max-h-60 min-h-7 w-full resize-none rounded-md bg-ground px-2 py-1 text-sm text-ink shadow-[inset_0_0_0_1px_var(--line-soft)] outline-none select-text placeholder:text-ink-3 focus:shadow-[inset_0_0_0_1px_var(--ink-3)]"
    />
  );
}
