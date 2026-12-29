import { Box3, MathUtils, Matrix4, Vector3, type PerspectiveCamera } from "three";

/** From the front, a bit from the right and from above, as products are photographed. */
export const VIEW = new Vector3(0.62, 0.42, 1).normalize();
export const ANGLE = 32;
/** After so many tries, everything is in the middle. */
const ROUNDS = 4;

function corners({ min, max }: Box3): Vector3[] {
  return [0, 1, 2, 3, 4, 5, 6, 7].map(
    (index) => new Vector3(index & 1 ? max.x : min.x, index & 2 ? max.y : min.y, index & 4 ? max.z : min.z),
  );
}

/** Moves the camera back until everything fits: the points if there are any, or else the box. Says where it looks.
 * `room` is the part of the height that nothing lies over. */
export function frame(camera: PerspectiveCamera, box: Box3, points: Vector3[] = [], from: Vector3 = VIEW, margin = 1.12, room = 1): Vector3 {
  const center = box.getCenter(new Vector3());
  const radius = Math.max(box.getSize(new Vector3()).length() / 2, 1e-6);
  const turn = new Matrix4().lookAt(from, new Vector3(), new Vector3(0, 1, 0)).invert();
  const half = Math.tan(MathUtils.degToRad(camera.fov / 2));
  const up = half * room;
  const side = half * camera.aspect;
  let distance = 0;
  const seen = (points.length > 0 ? points : corners(box)).map((point) => point.clone().sub(center).applyMatrix4(turn));
  const right = new Vector3(1, 0, 0).applyMatrix4(turn.clone().invert());
  const above = new Vector3(0, 1, 0).applyMatrix4(turn.clone().invert());
  // What is near looks larger, so the middle of the box is not the middle of the picture.
  for (let round = 0; round < ROUNDS; round += 1) {
    distance = 0;
    for (const { x, y, z } of seen) {
      distance = Math.max(distance, z + (Math.abs(x) * margin) / side, z + (Math.abs(y) * margin) / up);
    }
    const across = new Box3();
    for (const { x, y, z } of seen) across.expandByPoint(new Vector3(x / (distance - z), y / (distance - z), 0));
    const { x, y } = across.getCenter(new Vector3()).multiplyScalar(distance);
    if (!Number.isFinite(x + y)) break;
    center.addScaledVector(right, x).addScaledVector(above, y);
    for (const point of seen) point.set(point.x - x, point.y - y, point.z);
  }
  for (const { x, y, z } of seen) distance = Math.max(distance, z + (Math.abs(x) * margin) / side, z + (Math.abs(y) * margin) / up);
  camera.position.copy(center).addScaledVector(from, distance);
  camera.near = Math.max(radius / 500, distance / 5000);
  camera.far = distance + radius * 60;
  camera.lookAt(center);
  camera.updateProjectionMatrix();
  return center;
}
