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

type Canvas = OffscreenCanvas | HTMLCanvasElement;

let studio: { renderer: WebGLRenderer; scene: Scene; canvas: Canvas } | null = null;

/** In the window it is a usual canvas: WebKit on Linux draws nothing in 3D on the other kind. */
function newCanvas(): Canvas {
  if (typeof document === "undefined") return new OffscreenCanvas(SIDE, SIDE);
  return Object.assign(document.createElement("canvas"), { width: SIDE, height: SIDE });
}

/** Gets a PNG where the browser cannot write WebP. */
function pictureIn(canvas: Canvas): Promise<Blob> {
  const type = "image/webp";
  if ("convertToBlob" in canvas) return canvas.convertToBlob({ type, quality: QUALITY });
  return new Promise((resolve, reject) =>
    canvas.toBlob((blob) => (blob ? resolve(blob) : reject(new Error("The picture could not be kept."))), type, QUALITY),
  );
}

function enter() {
  if (studio) return studio;
  const canvas = newCanvas();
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
    const blob = await pictureIn(canvas);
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
