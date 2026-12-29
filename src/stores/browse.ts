/** What is shown: which assets, in which order, and which of them are selected. */
import { create } from "zustand";
import { api, messageOf, type Asset, type Counts, type Filter, type Kind, type MapKind, type SortBy } from "@/lib/api";

export const RECENT_DAYS = 14;
const recentStart = () => Date.now() - RECENT_DAYS * 86_400_000;

export type View = "all" | "favorites" | "recent" | "copies" | "broken" | Kind;

export interface Scope {
  libraryId?: number;
  rootId?: number;
  folder?: string;
  /** Instead of a library: a collection or a project. */
  collectionId?: number;
}

export interface Filters {
  formats: string[];
  minPixels: number | null;
  powerOfTwo: boolean;
  maps: MapKind[];
  triangles: [number, number] | null;
  animated: boolean;
  rigged: boolean;
  minSize: number | null;
  tags: number[];
  untagged: boolean;
  noted: boolean;
}

export const NO_FILTERS: Filters = {
  formats: [], minPixels: null, powerOfTwo: false, maps: [], triangles: null, animated: false, rigged: false, minSize: null,
  tags: [], untagged: false, noted: false,
};

export const countFilters = (filters: Filters) =>
  filters.formats.length + filters.maps.length + filters.tags.length +
  [filters.minPixels, filters.powerOfTwo, filters.triangles, filters.animated, filters.rigged, filters.minSize, filters.untagged, filters.noted].filter(Boolean).length;

interface Browse {
  view: View;
  scope: Scope;
  text: string;
  filters: Filters;
  sort: SortBy;
  descending: boolean;

  /** `null` until the first answer. */
  ids: number[] | null;
  /** Formats in this view, for the filter. */
  formatCounts: Counts["formats"];
  tagCounts: Counts["tags"];
  /** What each entry of the sidebar would show, with the search of now. */
  counts: { kinds: Counts["kinds"]; all: number; favorites: number; recent: number; copies: number; broken: number } | null;
  error: string | null;

  selected: Set<number>;
  /** The one that the keyboard moves from, and where a range began. */
  focused: number | null;
  anchor: number | null;
  /** An asset to scroll to. A new object each time, so that it works twice. */
  jump: { id: number };

  show: (view: View) => void;
  enter: (scope: Scope) => void;
  search: (text: string) => void;
  filter: (change: Partial<Filters>) => void;
  clearFilters: () => void;
  order: (sort: SortBy, descending: boolean) => void;
  refresh: () => Promise<void>;
  select: (id: number, how?: "one" | "toggle" | "range") => void;
  selectAll: () => void;
  selectNone: () => void;
  /** Selects one asset and scrolls to it, wherever it is. */
  reveal: (id: number) => void;
}

/** What counts in every view. */
function withoutView({ scope, text, filters }: Browse): Filter {
  const { animated, rigged, powerOfTwo, maps, tags, untagged, noted } = filters;
  return {
    ...scope, text, animated, rigged, powerOfTwo, maps, tags, untagged, noted,
    minPixels: filters.minPixels ?? undefined,
    triangles: filters.triangles ?? undefined,
    minSize: filters.minSize ?? undefined,
  };
}

function filterOf(now: Browse): Filter {
  const filter = withoutView(now);
  filter.formats = now.filters.formats;
  if (now.view === "recent") filter.addedAfter = recentStart();
  else if (now.view === "favorites") filter.favorites = true;
  else if (now.view === "broken") filter.broken = true;
  else if (now.view === "copies") filter.copies = true;
  else if (now.view !== "all") filter.kind = now.view;
  return filter;
}

/** Views that are only useful in one order. */
const OWN_ORDER: Partial<Record<View, SortBy>> = { recent: "added", copies: "copies" };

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
    filters: NO_FILTERS,
    sort: "name",
    descending: false,
    ids: null,
    counts: null,
    formatCounts: [],
    tagCounts: [],
    error: null,
    selected: new Set(),
    focused: null,
    anchor: null,
    jump: { id: 0 },

    // Formats and other filters of one category make no sense in the next.
    show: (view) => {
      if (view === get().view) return;
      const own = OWN_ORDER[view];
      const had = OWN_ORDER[get().view];
      ask({
        view,
        filters: NO_FILTERS,
        ...(own ? { sort: own, descending: true } : had && had === get().sort ? { sort: "name", descending: false } : {}),
      });
    },
    enter: (scope) => ask({ scope }),
    search: (text) => ask({ text }),
    filter: (change) => ask({ filters: { ...get().filters, ...change } }),
    clearFilters: () => ask({ text: "", filters: NO_FILTERS }),
    order: (sort, descending) => ask({ sort, descending }, true),

    refresh: async () => {
      const own = ++question;
      const now = get();
      const filter = filterOf(now);
      const about = withoutView(now);
      try {
        const ids = await api.assetIds(filter, now.sort, now.descending);
        if (own !== question) return;
        const there = new Set(ids);
        const still = (id: number | null) => (id !== null && there.has(id) ? id : null);
        set((now) => ({
          ids,
          error: null,
          selected: new Set([...now.selected].filter((id) => there.has(id))),
          focused: still(now.focused),
          anchor: still(now.anchor),
        }));
        // Counting takes longer in a large library, and the list does not need it. One
        // after the other, so that nobody counts for a view that was left already.
        const view = await api.assetCounts(filter);
        if (own !== question) return;
        set({ formatCounts: view.formats, tagCounts: view.tags });
        const all = await api.assetCounts(about);
        if (own !== question) return;
        const [broken, copies, recent, favorites] = await Promise.all([
          api.assetTotal({ ...about, broken: true }),
          api.assetTotal({ ...about, copies: true }),
          api.assetTotal({ ...about, addedAfter: recentStart() }),
          api.assetTotal({ ...about, favorites: true }),
        ]);
        if (own === question) set({ counts: { kinds: all.kinds, all: sum(all), favorites, recent, copies, broken } });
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
    reveal: (id) => {
      const go = () => set({ selected: new Set([id]), focused: id, anchor: id, jump: { id } });
      if (get().ids?.includes(id)) return go();
      set({ view: "all", scope: {}, text: "", filters: NO_FILTERS, sort: "name", descending: false });
      void get().refresh().then(go);
    },
  };
});

export const hasFilters = (now: Browse) => now.text !== "" || countFilters(now.filters) > 0;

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
