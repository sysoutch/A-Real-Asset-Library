import { Box3, Mesh, MeshLambertMaterial, PerspectiveCamera, BoxGeometry, Vector3 } from "three";
import { describe, expect, it } from "vitest";
import { ANGLE, frame } from "./camera";
import { boxOf, outlineOf, reasonOf } from "./open";

describe("frame", () => {
  it.each([[1, 1, 1], [40, 1, 1], [0.002, 0.05, 0.001], [1, 1, 600]])("shows all of a box of %d × %d × %d in the middle", (x, y, z) => {
    const mesh = new Mesh(new BoxGeometry(x, y, z), new MeshLambertMaterial());
    mesh.position.set(5, -3, 8);
    const camera = new PerspectiveCamera(ANGLE, 1.6);
    frame(camera, boxOf(mesh), outlineOf(mesh));
    camera.updateMatrixWorld();
    const seen = new Box3().setFromPoints(outlineOf(mesh).map((point) => point.project(camera)));
    expect(Math.max(...seen.min.toArray().map(Math.abs), seen.max.x, seen.max.y)).toBeLessThanOrEqual(1);
    const middle = seen.getCenter(new Vector3());
    expect(Math.abs(middle.x)).toBeLessThan(0.05);
    expect(Math.abs(middle.y)).toBeLessThan(0.05);
    // It fills the picture in one direction at least.
    expect(Math.max(seen.max.x, seen.max.y)).toBeGreaterThan(0.75);
  });
});

describe("reasonOf", () => {
  it("says damage in plain words, and keeps sentences", () => {
    expect(reasonOf(new RangeError("Offset is outside the bounds of the DataView"))).toMatch(/damaged/);
    expect(reasonOf(new Error("There is nothing to see in this file."))).toBe("There is nothing to see in this file.");
  });
});
