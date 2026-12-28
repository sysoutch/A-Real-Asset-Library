/** What is shown: which assets, in which order, and which of them are selected. */
import { create } from "zustand";
import { api, messageOf, type Asset, type Counts, type Filter, type Kind, type SortBy } from "@/lib/api";

export const RECENT_DAYS = 14;
const recentStart = () => Date.now() - RECENT_DAYS * 86_400_000;

export type View = "all" | "recent" | "broken" | Kind;

export interface Scope {
  libraryId?: number;
  rootId?: number;
  folder?: string;
}

interface Browse {
  view: View;
  scope: Scope;
  text: string;
  formats: string[];
  minPixels: number | null;
  sort: SortBy;
  descending: boolean;

  /** `null` until the first answer. */
  ids: number[] | null;
  /** Formats in this view, for the filter. */
  formatCounts: Counts["formats"];
  /** What each entry of the sidebar would show, with the search of now. */
  counts: { kinds: Counts["kinds"]; all: number; recent: number; broken: number } | null;
  error: string | null;

  selected: Set<number>;
  /** The one that the keyboard moves from, and where a range began. */
  focused: number | null;
  anchor: number | null;

  show: (view: View) => void;
  enter: (scope: Scope) => void;
  search: (text: string) => void;
  filter: (change: Partial<Pick<Browse, "formats" | "minPixels">>) => void;
  clearFilters: () => void;
  order: (sort: SortBy, descending: boolean) => void;
  refresh: () => Promise<void>;
  select: (id: number, how?: "one" | "toggle" | "range") => void;
  selectAll: () => void;
  selectNone: () => void;
}

function filterOf(now: Browse): Filter {
  const filter: Filter = { ...now.scope, text: now.text, formats: now.formats };
  if (now.minPixels) filter.minPixels = now.minPixels;
  if (now.view === "recent") filter.addedAfter = recentStart();
  else if (now.view === "broken") filter.broken = true;
  else if (now.view !== "all") filter.kind = now.view;
  return filter;
}

const sum = (counts: Counts) => Object.values(counts.kinds).reduce((all, one) => all + one, 0);

/** Only the newest question counts, answers to older ones are dropped. */
let question = 0;

export const useBrowse = create<Browse>()((set, get) => {
  const ask = (change: Partial<Browse>, keepSelection = false) => {
    set(keepSelection ? change : { ...change, selected: new Set(), focused: null, anchor: null });
    void get().refresh();
  };
  return {
    view: "all",
    scope: {},
    text: "",
    formats: [],
    minPixels: null,
    sort: "name",
    descending: false,
    ids: null,
    counts: null,
    formatCounts: [],
    error: null,
    selected: new Set(),
    focused: null,
    anchor: null,

    // Formats of one category make no sense in the next.
    show: (view) =>
      ask({
        view,
        formats: [],
        ...(view === "recent" ? { sort: "added" as const, descending: true } : {}),
        ...(get().view === "recent" && view !== "recent" ? { sort: "name" as const, descending: false } : {}),
      }),
    enter: (scope) => ask({ scope }),
    search: (text) => ask({ text }),
    filter: (change) => ask(change),
    clearFilters: () => ask({ text: "", formats: [], minPixels: null }),
    order: (sort, descending) => ask({ sort, descending }, true),

    refresh: async () => {
      const own = ++question;
      const now = get();
      const filter = filterOf(now);
      const about: Filter = { ...now.scope, text: now.text };
      if (now.minPixels) about.minPixels = now.minPixels;
      try {
        const [ids, view, all, broken, recent] = await Promise.all([
          api.assetIds(filter, now.sort, now.descending),
          api.assetCounts(filter),
          api.assetCounts(about),
          api.assetCounts({ ...about, broken: true }),
          api.assetCounts({ ...about, addedAfter: recentStart() }),
        ]);
        if (own !== question) return;
        const there = new Set(ids);
        set((now) => {
          const selected = new Set([...now.selected].filter((id) => there.has(id)));
          return {
            ids,
            formatCounts: view.formats,
            counts: { kinds: all.kinds, all: sum(all), recent: sum(recent), broken: sum(broken) },
            error: null,
            selected,
            focused: now.focused !== null && there.has(now.focused) ? now.focused : null,
            anchor: now.anchor !== null && there.has(now.anchor) ? now.anchor : null,
          };
        });
      } catch (error) {
        if (own === question) set({ ids: [], error: messageOf(error) });
      }
    },

    select: (id, how = "one") => {
      const { selected, anchor, ids } = get();
      if (how === "range" && anchor !== null && ids) {
        const [from, to] = [ids.indexOf(anchor), ids.indexOf(id)].sort((a, b) => a - b);
        set({ selected: new Set(ids.slice(from, to + 1)), focused: id });
      } else if (how === "toggle") {
        const next = new Set(selected);
        if (!next.delete(id)) next.add(id);
        set({ selected: next, focused: id, anchor: id });
      } else {
        set({ selected: new Set([id]), focused: id, anchor: id });
      }
    },
    selectAll: () => set((now) => ({ selected: new Set(now.ids) })),
    selectNone: () => set({ selected: new Set(), anchor: null }),
  };
});

export const hasFilters = (now: Browse) => now.text !== "" || now.formats.length > 0 || now.minPixels !== null;

/** The assets themselves, fetched when they come into view. */
interface Rows {
  rows: Map<number, Asset>;
  want: (ids: number[]) => void;
  /** Fetches all that are known again, because something changed. */
  renew: () => void;
}

/** So many are kept. Enough to scroll back a long way. */
const MOST_ROWS = 6000;
let wanted = new Set<number>();
let asking = false;

export const useRows = create<Rows>()((set, get) => {
  const fetchWanted = async () => {
    const ids = [...wanted];
    wanted = new Set();
    asking = false;
    if (ids.length === 0) return;
    try {
      const assets = await api.assets(ids);
      set(({ rows }) => {
        const next = new Map(rows);
        for (const asset of assets) {
          next.delete(asset.id);
          next.set(asset.id, asset);
        }
        // A map remembers its order, so the oldest go first.
        for (const id of next.keys()) {
          if (next.size <= MOST_ROWS) break;
          next.delete(id);
        }
        return { rows: next };
      });
    } catch {
      // They are asked for again when they come into view the next time.
    }
  };
  return {
    rows: new Map(),
    want: (ids) => {
      const { rows } = get();
      for (const id of ids) if (!rows.has(id)) wanted.add(id);
      if (wanted.size > 0 && !asking) {
        asking = true;
        setTimeout(fetchWanted, 0);
      }
    },
    renew: () => {
      wanted = new Set([...wanted, ...get().rows.keys()]);
      void fetchWanted();
    },
  };
});
