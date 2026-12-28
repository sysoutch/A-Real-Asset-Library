import { describe, expect, it } from "vitest";
import { countOf, formatAgo, formatLength, formatPixels, formatShort, formatSize, lastPart } from "./format";
import { commonName } from "./names";
import { buildTree } from "./tree";

describe("format", () => {
  it("writes sizes without strange steps", () => {
    expect(formatSize(0)).toBe("0 B");
    expect(formatSize(1023)).toBe("1023 B");
    expect(formatSize(1536)).toBe("1.5 KB");
    expect(formatSize(1024 * 1024 - 1)).toBe("1 MB");
    expect(formatSize(250 * 1024 * 1024)).toBe("250 MB");
  });
  it("counts in words", () => {
    expect(countOf(1, "asset")).toBe("1 asset");
    expect(countOf(12345, "asset")).toBe("12,345 assets");
    expect(formatAgo(0, 59_000)).toBe("just now");
    expect(formatAgo(0, 3_600_000)).toBe("1 hour ago");
    expect(formatPixels(null, 4)).toBeNull();
  });
  it("writes lengths in a unit that fits", () => {
    expect(formatLength(0.254)).toBe("25.4 cm");
    expect(formatLength(12)).toBe("12 m");
    expect(formatLength(0.004)).toBe("4 mm");
    expect(formatShort(12_345)).toBe("12.3K");
  });
  it("finds the name that textures share", () => {
    expect(commonName(["Bark_1_Albedo", "Bark_1_AO", "bark_1_Normal"])).toBe("Bark_1");
    expect(commonName(["oak", "pine"])).toBe("oak");
  });
  it("finds the last part of a path", () => {
    expect(lastPart("C:\\Art\\Wood\\")).toBe("Wood");
    expect(lastPart("C:\\")).toBe("C:");
  });
});

describe("buildTree", () => {
  it("adds folders in between, and counts everything inside", () => {
    const tree = buildTree([["", 2], ["a/b/c", 3], ["a/d", 1], ["a2", 5]]);
    expect(tree.map((node) => [node.name, node.count])).toEqual([["a", 4], ["a2", 5]]);
    expect(tree[0].children.map((node) => node.path)).toEqual(["a/b", "a/d"]);
    expect(tree[0].children[0].children[0].count).toBe(3);
  });
});
