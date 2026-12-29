import { NeutralToneMapping, PerspectiveCamera, Scene, WebGLRenderer } from "three";
import type { Measured } from "@/lib/api";
import { ANGLE, frame } from "./camera";
import { Bones, boxOf, discard, jointsOf, openModel, outlineOf, pose, type Dress } from "./open";
import { aim, keyLight, STUDIO_BRIGHTNESS, studioLight } from "./studio";

/** Twice the size of a usual tile, for screens with small pixels. */
const SIDE = 640;
const QUALITY = 0.88;

export interface Still {
  picture: ArrayBuffer;
  measured: Measured;
}

let studio: { renderer: WebGLRenderer; scene: Scene; canvas: OffscreenCanvas } | null = null;

function enter() {
  if (studio) return studio;
  const canvas = new OffscreenCanvas(SIDE, SIDE);
  const renderer = new WebGLRenderer({ canvas, alpha: true, antialias: true, preserveDrawingBuffer: true });
  renderer.setSize(SIDE, SIDE, false);
  renderer.toneMapping = NeutralToneMapping;
  renderer.shadowMap.enabled = true;
  const scene = new Scene();
  scene.environment = studioLight(renderer);
  scene.environmentIntensity = STUDIO_BRIGHTNESS;
  return (studio = { renderer, scene, canvas });
}

/** Opens a model and takes a picture of it. */
export async function takeStill(url: string, format: string, dresses: Dress[], turned: boolean): Promise<Still> {
  const { renderer, scene, canvas } = enter();
  const { object, clips, measured } = await openModel(url, format, renderer, dresses, turned);
  const light = keyLight();
  const bare = measured.meshes === 0;
  if (bare && clips[0]) pose(object, clips[0]);
  const bones = bare ? new Bones(object, SIDE / 40) : null;
  try {
    const box = boxOf(object);
    if (box.isEmpty()) throw new Error("There is nothing to see in this file.");
    aim(light, box);
    scene.add(object, light, light.target);
    if (bones) scene.add(bones);
    const camera = new PerspectiveCamera(ANGLE, 1);
    frame(camera, box, bare ? jointsOf(object) : outlineOf(object));
    renderer.render(scene, camera);
    const blob = await canvas.convertToBlob({ type: "image/webp", quality: QUALITY });
    return { picture: await blob.arrayBuffer(), measured };
  } finally {
    scene.remove(object, light, light.target);
    bones?.removeFromParent();
    bones?.dispose();
    light.dispose();
    discard(object);
    renderer.renderLists.dispose();
  }
}
