import { Box3, Mesh, MeshLambertMaterial, PerspectiveCamera, BoxGeometry, Vector3 } from "three";
import { describe, expect, it } from "vitest";
import { ANGLE, frame } from "./camera";
import { boxOf, faceFront, outlineOf, reasonOf } from "./open";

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

describe("faceFront", () => {
  const nose = () => {
    const mesh = new Mesh(new BoxGeometry(0.1, 0.1, 0.1), new MeshLambertMaterial());
    mesh.position.set(0, 1, -2);
    return mesh;
  };
  it("turns what A Real Engine made towards the camera, and leaves the thing itself alone", () => {
    const mesh = nose();
    expect(boxOf(faceFront(mesh, "A Real Engine", false)).getCenter(new Vector3()).z).toBeCloseTo(2);
    expect(mesh.position.toArray()).toEqual([0, 1, -2]);
  });
  it.each([["A Real Engine", -2], [undefined, 2]])("shows the other side of what the user turned: %s", (madeWith, z) => {
    expect(boxOf(faceFront(nose(), madeWith, true)).getCenter(new Vector3()).z).toBeCloseTo(z);
  });
  it.each([undefined, "Khronos glTF Blender I/O v4.5.47"])("leaves the rest as it is: %s", (madeWith) => {
    expect(boxOf(faceFront(nose(), madeWith, false)).getCenter(new Vector3()).z).toBeCloseTo(-2);
  });
});

describe("reasonOf", () => {
  it("says damage in plain words, and keeps sentences", () => {
    expect(reasonOf(new RangeError("Offset is outside the bounds of the DataView"))).toMatch(/damaged/);
    expect(reasonOf(new Error("There is nothing to see in this file."))).toBe("There is nothing to see in this file.");
  });
});
