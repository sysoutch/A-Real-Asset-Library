import {
  AnimationMixer, Bone, Box3, Color, DoubleSide, Float32BufferAttribute, Group, Light, LoadingManager, Mesh, MeshLambertMaterial,
  MeshPhongMaterial, MeshStandardMaterial, Points, PointsMaterial, SkeletonHelper, Texture, Vector3, type AnimationClip,
  type BufferGeometry, type Material, type Object3D, type WebGLRenderer,
} from "three";
import type { Measured } from "@/lib/api";
import { buildMaterial, type MaterialParts } from "./material";

export interface Opened {
  object: Object3D;
  clips: AnimationClip[];
  /** Files that it names and that could not be found. */
  lost: string[];
  measured: Measured;
  /** What one unit is, or `null` if nobody knows. */
  toMeters: number | null;
}

/** A material for one of the materials of a model, from the pack that it came in. */
export type Dress = MaterialParts & { name: string };

/** What a model without materials looks like. */
const CLAY = 0xb8b4ac;
export const clay = () => new MeshStandardMaterial({ color: CLAY, roughness: 0.75, metalness: 0, side: DoubleSide });

/** In 3D printing and scanning, up is mostly Z. */
const standUp = (object: Object3D) => {
  object.rotation.x = -Math.PI / 2;
  const group = new Group();
  group.add(object);
  return group;
};

/** What A Real Engine writes into its files as the program that made them. */
const REAL_ENGINE = "A Real Engine";

/** Things of A Real Engine look along -Z, away from the camera. Others look along +Z, as glTF wants it.
 * Where that is wrong, the user has `turned` it. Only what is shown gets turned, never the file. */
export function faceFront(object: Object3D, madeWith: string | undefined, turned: boolean): Object3D {
  if ((madeWith === REAL_ENGINE) === turned) return object;
  // Around it, because an animation may move the object itself.
  const group = new Group();
  group.rotation.y = Math.PI;
  group.add(object);
  return group;
}

type Loaded = { object: Object3D; clips?: AnimationClip[]; toMeters?: number; madeWith?: string };

async function load(url: string, format: string, manager: LoadingManager, renderer: WebGLRenderer): Promise<Loaded> {
  switch (format) {
    case "glb":
    case "gltf": {
      const [{ GLTFLoader }, { DRACOLoader }, { KTX2Loader }, { MeshoptDecoder }] = await Promise.all([
        import("three/addons/loaders/GLTFLoader.js"),
        import("three/addons/loaders/DRACOLoader.js"),
        import("three/addons/loaders/KTX2Loader.js"),
        import("three/addons/libs/meshopt_decoder.module.js"),
      ]);
      const draco = new DRACOLoader();
      const ktx2 = new KTX2Loader().detectSupport(renderer);
      try {
        const loader = new GLTFLoader(manager).setDRACOLoader(draco).setKTX2Loader(ktx2).setMeshoptDecoder(MeshoptDecoder);
        const { scene, animations, asset } = await loader.loadAsync(url);
        return { object: scene, clips: animations, toMeters: 1, madeWith: asset.generator };
      } finally {
        draco.dispose();
        ktx2.dispose();
      }
    }
    case "fbx": {
      const { FBXLoader } = await import("three/addons/loaders/FBXLoader.js");
      const object = await new FBXLoader(manager).loadAsync(url);
      // One unit is a centimeter, times this factor.
      const factor = Number(object.userData.unitScaleFactor ?? 1);
      return { object, clips: object.animations, toMeters: factor / 100 };
    }
    case "obj": {
      const [{ OBJLoader }, { MTLLoader }] = await Promise.all([
        import("three/addons/loaders/OBJLoader.js"),
        import("three/addons/loaders/MTLLoader.js"),
      ]);
      const answer = await fetch(url);
      if (!answer.ok) throw new Error(await answer.text());
      const text = await answer.text();
      const loader = new OBJLoader(manager);
      const wanted = /^\s*mtllib\s+(.+?)\s*$/m.exec(text)?.[1];
      if (wanted) {
        const folder = url.slice(0, url.lastIndexOf("/") + 1);
        try {
          const materials = await new MTLLoader(manager).setPath(folder).setResourcePath(folder).loadAsync(encodeURI(wanted.replaceAll("\\", "/")));
          materials.preload();
          loader.setMaterials(materials);
        } catch {
          // The shape can be seen without. The manager has noted that it is missing.
        }
      }
      return { object: loader.parse(text) };
    }
    case "stl": {
      const { STLLoader } = await import("three/addons/loaders/STLLoader.js");
      return { object: standUp(new Mesh(await new STLLoader(manager).loadAsync(url), clay())) };
    }
    case "ply": {
      const { PLYLoader } = await import("three/addons/loaders/PLYLoader.js");
      return { object: standUp(fromPly(await new PLYLoader(manager).loadAsync(url))) };
    }
    case "usd":
    case "usdz": {
      const { USDLoader } = await import("three/addons/loaders/USDLoader.js");
      return { object: await new USDLoader(manager).loadAsync(url) };
    }
    case "dae": {
      const { ColladaLoader } = await import("three/addons/loaders/ColladaLoader.js");
      const found = await new ColladaLoader(manager).loadAsync(url);
      if (!found) throw new Error("This Collada file cannot be read.");
      // The loader brings it to meters by itself.
      return { object: found.scene, clips: found.scene.animations, toMeters: 1 };
    }
    default:
      throw new Error("The viewer cannot open this format.");
  }
}

function fromPly(geometry: BufferGeometry): Object3D {
  for (const [name, attribute] of Object.entries(geometry.attributes)) {
    // Graphics cards do not take numbers of this size.
    if (attribute.array instanceof Float64Array) {
      geometry.setAttribute(name, new Float32BufferAttribute(attribute.array, attribute.itemSize));
    }
  }
  const colored = geometry.hasAttribute("color");
  if (!geometry.index) {
    geometry.computeBoundingSphere();
    const size = (geometry.boundingSphere?.radius ?? 1) / 200;
    return new Points(geometry, new PointsMaterial({ size, color: colored ? 0xffffff : 0xb8b4ac, vertexColors: colored }));
  }
  if (!geometry.hasAttribute("normal")) geometry.computeVertexNormals();
  const material = clay();
  if (colored) material.setValues({ vertexColors: true, color: 0xffffff });
  return new Mesh(geometry, material);
}

/** Older formats describe a material in another way. All of them get the one that is used today. */
function modern(old: Material, part: string): Material {
  if (!(old instanceof MeshPhongMaterial || old instanceof MeshLambertMaterial)) return old;
  const { name, color, map, normalMap, normalScale, bumpMap, bumpScale, alphaMap, aoMap, emissive, emissiveMap, emissiveIntensity } = old;
  // Only phong knows how shiny it is.
  const shininess = old instanceof MeshPhongMaterial ? old.shininess : 0;
  const material = new MeshStandardMaterial({
    name, color, map, normalMap, normalScale, bumpMap, bumpScale, alphaMap, aoMap, emissive, emissiveMap, emissiveIntensity,
    roughness: Math.min(0.9, Math.max(0.35, Math.sqrt(2 / (shininess + 2)))),
    metalness: 0,
    side: DoubleSide,
    opacity: old.opacity,
    transparent: old.transparent,
    alphaTest: old.alphaTest,
    vertexColors: old.vertexColors,
  });
  // Exporters like to multiply a texture with black.
  if (map && color.getHex() === 0) material.color = new Color(0xffffff);
  if (map && HOLES.test(`${name} ${map.name} ${part}`)) material.alphaTest = 0.4;
  old.dispose();
  return material;
}

/** Those have holes in their textures, and older formats do not say so. */
const HOLES = /transparen|opacity|leaf|leaves|foliage|grass|bush|fern|branch|ivy|plant|fence|hair|card/i;

const LESS_DETAIL = /[_\-. ]lod_?[1-9]\d*$/i;
const FULL_DETAIL = /[_\-. ]lod_?0$/i;
/** Simple shapes for the physics of engines, not made to be seen. */
const COLLISION = /^(ucx|ubx|usp|ucp)_/i;

/** Leaves only what is meant to be seen. */
function tidy(object: Object3D) {
  const names: string[] = [];
  object.traverse((part) => void names.push(part.name));
  const levels = names.some((name) => FULL_DETAIL.test(name));
  const changed = new Map<Material, Material>();
  const lights: Object3D[] = [];
  object.traverse((part) => {
    if (part instanceof Light) lights.push(part);
    if ((levels && LESS_DETAIL.test(part.name)) || COLLISION.test(part.name)) part.visible = false;
    if (!(part instanceof Mesh)) return;
    const change = (old: Material) => {
      if (!changed.has(old)) changed.set(old, modern(old, part.name));
      return changed.get(old)!;
    };
    part.material = Array.isArray(part.material) ? part.material.map(change) : change(part.material);
    if (!part.geometry.hasAttribute("normal")) part.geometry.computeVertexNormals();
    part.castShadow = true;
    part.receiveShadow = true;
  });
  // The light comes from the viewer.
  for (const light of lights) light.removeFromParent();
}

export function boxOf(object: Object3D): Box3 {
  object.updateMatrixWorld(true);
  const box = new Box3();
  object.traverseVisible((part) => {
    if (part instanceof Mesh || part instanceof Points) {
      // Only this part, its children come by themselves.
      const { geometry } = part;
      if ("computeBoundingBox" in part && typeof part.computeBoundingBox === "function") {
        part.computeBoundingBox();
        box.union((part as unknown as { boundingBox: Box3 }).boundingBox.clone().applyMatrix4(part.matrixWorld));
      } else {
        if (!geometry.boundingBox) geometry.computeBoundingBox();
        if (geometry.boundingBox && !geometry.boundingBox.isEmpty()) box.union(geometry.boundingBox.clone().applyMatrix4(part.matrixWorld));
      }
    }
  });
  if (!box.isEmpty()) return box;
  // An animation without a body: its bones say how large it is.
  const at = new Vector3();
  object.traverse((part) => {
    if (part instanceof Bone) box.expandByPoint(part.getWorldPosition(at));
  });
  return box;
}

/** So many points of a model are enough to know its outline. */
const OUTLINE = 6000;

export function outlineOf(object: Object3D, most = OUTLINE): Vector3[] {
  const parts: Mesh[] = [];
  object.traverseVisible((part) => part instanceof Mesh && parts.push(part));
  const all = parts.reduce((sum, part) => sum + (part.geometry.getAttribute("position")?.count ?? 0), 0);
  const step = Math.max(1, Math.floor(all / most));
  const points: Vector3[] = [];
  for (const part of parts) {
    const count = part.geometry.getAttribute("position")?.count ?? 0;
    for (let index = 0; index < count; index += step) {
      const point = part.getVertexPosition(index, new Vector3()).applyMatrix4(part.matrixWorld);
      if (Number.isFinite(point.x + point.y + point.z)) points.push(point);
    }
  }
  return points;
}

function measure({ object, clips = [], toMeters }: Loaded): Measured {
  let triangles = 0;
  let vertices = 0;
  let meshes = 0;
  let bones = 0;
  const materials = new Set<Material>();
  object.traverse((part) => {
    if (part instanceof Bone) bones += 1;
    if (!(part instanceof Mesh || part instanceof Points)) return;
    meshes += 1;
    for (const material of [part.material].flat()) materials.add(material);
    const count = part.geometry.getAttribute("position")?.count ?? 0;
    vertices += count;
    if (part instanceof Mesh) triangles += Math.floor((part.geometry.index?.count ?? count) / 3);
  });
  const box = boxOf(object);
  const scale = toMeters ?? 1;
  const sides = box.getSize(new Vector3()).multiplyScalar(scale).toArray();
  const real = !box.isEmpty() && sides.every(Number.isFinite);
  return {
    triangles, vertices, meshes, bones,
    materials: materials.size,
    animations: clips.length,
    size: real ? sides : null,
    inMeters: toMeters !== undefined,
  };
}

/** Opens a model with all that belongs to it. */
export async function openModel(url: string, format: string, renderer: WebGLRenderer, dresses: Dress[], turned: boolean): Promise<Opened> {
  const manager = new LoadingManager();
  const lost = new Set<string>();
  manager.onError = (address) => {
    if (address !== url) lost.add(decodeURIComponent(address.split(/[\\/]/).pop() ?? address));
  };
  // A file name may have this sign in it, and it would cut the address off.
  manager.setURLModifier((address) => (/^(blob|data):/.test(address) ? address : address.replaceAll("#", "%23")));
  let busy = false;
  let rest = () => {};
  manager.onStart = () => void (busy = true);
  manager.onLoad = () => {
    busy = false;
    rest();
  };
  const loaded = await load(url, format, manager, renderer);
  // Some loaders are done before their textures are.
  if (busy) await new Promise<void>((resolve) => (rest = resolve));
  tidy(loaded.object);
  dropLost(loaded.object);
  // What a file names does not matter where the pack has something else.
  if (await dressUp(loaded.object, dresses, renderer)) lost.clear();
  tone(loaded.object);
  const measured = measure(loaded);
  if (measured.meshes === 0 && !measured.bones) throw new Error("There is nothing to see in this file.");
  return { object: faceFront(loaded.object, loaded.madeWith, turned), clips: loaded.clips ?? [], lost: [...lost], measured, toMeters: loaded.toMeters ?? null };
}

/** Whiter than any paint, which hides the shape. */
const GLARING = 0.6;

function isWhite(geometry: BufferGeometry): boolean {
  const colors = geometry.getAttribute("color");
  for (let index = 0; index < (colors?.count ?? 0); index += 1) {
    if (Math.min(colors.getX(index), colors.getY(index), colors.getZ(index)) < GLARING) return false;
  }
  return true;
}

/** A model that is all white has just not been given a look. */
function tone(object: Object3D) {
  const all = new Set<MeshStandardMaterial>();
  let plain = true;
  object.traverse((part) => {
    if (!(part instanceof Mesh)) return;
    for (const material of [part.material].flat() as Material[]) {
      if (!(material instanceof MeshStandardMaterial) || material.map || (material.vertexColors && !isWhite(part.geometry))) plain = false;
      else if (Math.min(...material.color.toArray()) < GLARING) plain = false;
      else all.add(material);
    }
  });
  if (plain) for (const material of all) material.color.set(CLAY);
}

/** Without its picture, a texture would make everything black. */
function dropLost(object: Object3D) {
  object.traverse((part) => {
    if (!(part instanceof Mesh)) return;
    for (const material of [part.material].flat() as Material[]) {
      if (!(material instanceof MeshStandardMaterial)) continue;
      for (const [key, value] of Object.entries(material)) {
        if (value instanceof Texture && !value.image) Object.assign(material, { [key]: null });
      }
      // Black without a reason is a material that nobody has set up.
      if (!material.map && !material.name.match(/black|dark/i) && material.color.getHex() === 0) material.color.set(CLAY);
    }
  });
}

/** Shaders of a pack's own do not say in a known way that a texture has holes. */
function withHoles(dress: Dress): Dress {
  const base = dress.maps.find(({ map }) => map === "baseColor")?.url ?? "";
  const holes = dress.cutoff == null && !dress.transparent && HOLES.test(`${dress.name} ${base.split("/").pop()}`);
  return holes ? { ...dress, cutoff: 0.4 } : dress;
}

/** The materials of the pack are what its maker saw, so they go before those of the file. Says if all are from there. */
async function dressUp(object: Object3D, dresses: Dress[], renderer: WebGLRenderer): Promise<boolean> {
  if (dresses.length === 0) return false;
  let all = true;
  const made = new Map<string, Promise<Material>>();
  const change = async (old: Material): Promise<Material> => {
    const dress = dresses.find(({ name }) => name === old.name);
    if (!dress || (dress.maps.length === 0 && old instanceof MeshStandardMaterial && old.map)) {
      all = false;
      return old;
    }
    if (!made.has(old.name)) {
      made.set(old.name, buildMaterial(renderer, withHoles(dress)).then(({ material }) => Object.assign(material, { name: old.name })));
    }
    return made.get(old.name)!;
  };
  const meshes: Mesh[] = [];
  object.traverse((part) => part instanceof Mesh && meshes.push(part));
  for (const mesh of meshes) {
    mesh.material = Array.isArray(mesh.material) ? await Promise.all(mesh.material.map(change)) : await change(mesh.material);
  }
  return all;
}

/** The middle of a movement, where it can best be guessed what it is. */
export function pose(object: Object3D, clip: AnimationClip) {
  const mixer = new AnimationMixer(object);
  mixer.clipAction(clip).play();
  mixer.setTime(clip.duration / 2);
  object.updateMatrixWorld(true);
}

const BONE = 0xe2735f;
const JOINT = 7;

/** Lines for the bones and dots where they meet. Goes into the scene, not into the object. */
export class Bones extends Group {
  constructor(object: Object3D, joint = JOINT) {
    super();
    const lines = new SkeletonHelper(object);
    const color = new Color(BONE);
    lines.setColors(color, color);
    const dots = new Points(lines.geometry, new PointsMaterial({ color: BONE, size: joint, sizeAttenuation: false, transparent: true }));
    dots.matrixAutoUpdate = false;
    dots.matrix = lines.matrix;
    this.add(lines, dots);
    for (const part of [lines, dots]) {
      part.frustumCulled = false;
      part.renderOrder = 1;
      Object.assign(part.material, { depthTest: false, toneMapped: false });
    }
  }

  dispose() {
    for (const part of this.children as (SkeletonHelper | Points)[]) {
      part.geometry.dispose();
      (part.material as Material).dispose();
    }
  }
}

/** Where the bones meet. */
export function jointsOf(object: Object3D): Vector3[] {
  const all: Vector3[] = [];
  object.traverse((part) => part instanceof Bone && all.push(part.getWorldPosition(new Vector3())));
  return all;
}

/** Loaders say what went wrong in the words of a programmer. */
export function reasonOf(error: unknown): string {
  const damaged = "The file seems to be damaged, or it was only copied in part.";
  if (error instanceof RangeError || error instanceof TypeError || error instanceof SyntaxError) return damaged;
  const text = error instanceof Error ? error.message : String(error);
  if (/bounds|typed array|unexpected (end|token)|magic|invalid/i.test(text)) return damaged;
  return text || damaged;
}

/** Gives the memory of a model back. */
export function discard(object: Object3D) {
  object.traverse((part) => {
    if (!(part instanceof Mesh || part instanceof Points)) return;
    part.geometry.dispose();
    for (const material of [part.material].flat() as Material[]) {
      for (const value of Object.values(material)) {
        if (value?.isTexture) {
          value.source?.data?.close?.();
          value.dispose();
        }
      }
      material.dispose();
    }
  });
}
