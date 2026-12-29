import { expect, test } from "vitest";
import type { Collection } from "@/lib/api";
import { asTree, wayTo } from "@/stores/collections";
import { offersFor } from "./tag-editor";

const collection = (id: number, name: string, parentId: number | null = null, isProject = false): Collection => ({
  id, name, parentId, isProject, note: "", assets: 0,
});

test("collections are a tree with projects first", () => {
  const all = [collection(1, "Alpha"), collection(2, "Beta", 3), collection(3, "Zoo", null, true), collection(4, "Cage", 2)];
  expect(asTree(all).map(({ collection, depth }) => [collection.name, depth])).toEqual([
    ["Zoo", 0], ["Beta", 1], ["Cage", 2], ["Alpha", 0],
  ]);
  expect(wayTo(all, 4).map((one) => one.name)).toEqual(["Zoo", "Beta", "Cage"]);
  expect(wayTo(all, 9)).toEqual([]);
});

test("tags that begin with the text are offered first", () => {
  const tags = [
    { id: 1, name: "driftwood", count: 9 }, { id: 2, name: "Wood", count: 1 },
    { id: 3, name: "woodland", count: 4 }, { id: 4, name: "stone", count: 5 },
  ];
  expect(offersFor(tags, " wOO", []).map((tag) => tag.id)).toEqual([3, 2, 1]);
  expect(offersFor(tags, "wood", [2, 3]).map((tag) => tag.id)).toEqual([1]);
});
