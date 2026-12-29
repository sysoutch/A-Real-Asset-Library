import { DirectionalLight, PMREMGenerator, type Box3, type Texture, type WebGLRenderer, Vector3 } from "three";
import { RoomEnvironment } from "three/addons/environments/RoomEnvironment.js";

/** Soft light from all sides, as in the studio of a photographer. */
export function studioLight(renderer: WebGLRenderer): Texture {
  const maker = new PMREMGenerator(renderer);
  const room = new RoomEnvironment();
  const { texture } = maker.fromScene(room, 0.04);
  room.dispose();
  maker.dispose();
  return texture;
}

export const STUDIO_BRIGHTNESS = 0.62;

/** The one lamp that has a direction and throws a shadow. */
export function keyLight(): DirectionalLight {
  const light = new DirectionalLight(0xffffff, 1.5);
  light.castShadow = true;
  light.shadow.mapSize.set(2048, 2048);
  light.shadow.radius = 4;
  light.shadow.intensity = 0.75;
  return light;
}

export function aim(light: DirectionalLight, box: Box3) {
  const center = box.getCenter(new Vector3());
  const radius = Math.max(box.getSize(new Vector3()).length() / 2, 1e-6);
  light.position.set(0.7, 1.6, 0.9).normalize().multiplyScalar(radius * 3).add(center);
  light.target.position.copy(center);
  const camera = light.shadow.camera;
  camera.left = camera.bottom = -radius * 1.6;
  camera.right = camera.top = radius * 1.6;
  camera.near = radius * 0.5;
  camera.far = radius * 7;
  light.shadow.normalBias = radius / 400;
  light.shadow.bias = -0.0004;
  camera.updateProjectionMatrix();
}
