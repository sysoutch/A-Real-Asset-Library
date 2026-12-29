import {
  Color, DoubleSide, LinearMipmapLinearFilter, Mesh, MeshStandardMaterial, NoBlending, NoColorSpace, OrthographicCamera, PlaneGeometry,
  RepeatWrapping, ShaderMaterial, SRGBColorSpace, Texture, TextureLoader, Vector4, WebGLRenderTarget, type WebGLRenderer,
} from "three";
import type { MapKind } from "@/lib/api";

export interface MaterialParts {
  maps: { map: MapKind; url: string; scale?: [number, number] }[];
  color?: [number, number, number, number] | null;
  metallic?: number | null;
  smoothness?: number | null;
  cutoff?: number | null;
  transparent?: boolean;
}

type Value = "occlusion" | "roughness" | "metallic";
/** Where a value is: which map, which channel (3 is alpha), and if it is upside down. */
type Where = [map: MapKind, channel: 0 | 1 | 2 | 3, inverted?: true];

/** The same as `Map::parts` in maps.rs. A map of its own goes before a packed one. */
const SOURCES: Record<Value, Where[]> = {
  occlusion: [["occlusion", 0], ["orm", 0], ["rma", 2], ["mra", 2], ["maskMap", 1]],
  roughness: [
    ["roughness", 0], ["glossiness", 0, true], ["orm", 1], ["rma", 0], ["mra", 1], ["srm", 1], ["metallicRoughness", 1],
    ["maskMap", 3, true], ["metallicSmoothness", 3, true], ["specularSmoothness", 3, true],
  ],
  metallic: [["metallic", 0], ["orm", 2], ["rma", 1], ["mra", 0], ["srm", 2], ["metallicRoughness", 2], ["maskMap", 0], ["metallicSmoothness", 0]],
};

const PACK = /* glsl */ `
  varying vec2 at;
  uniform sampler2D occlusion, roughness, metallic;
  uniform vec4 occlusionFrom, roughnessFrom, metallicFrom;
  uniform vec3 inverted, plain;
  float pick(sampler2D map, vec4 from, float turned, float plain) {
    if (from == vec4(0.0)) return plain;
    float value = dot(texture2D(map, at), from);
    return turned > 0.5 ? 1.0 - value : value;
  }
  void main() {
    gl_FragColor = vec4(
      pick(occlusion, occlusionFrom, inverted.x, plain.x),
      pick(roughness, roughnessFrom, inverted.y, plain.y),
      pick(metallic, metallicFrom, inverted.z, plain.z), 1.0);
  }`;

/** Puts three values from wherever they are into the one texture that three.js wants. */
function pack(renderer: WebGLRenderer, found: Partial<Record<Value, { texture: Texture; from: Where }>>): WebGLRenderTarget {
  const images = Object.values(found).map(({ texture }) => texture.image as ImageBitmap);
  const width = Math.max(...images.map((image) => image.width));
  const height = Math.max(...images.map((image) => image.height));
  const target = new WebGLRenderTarget(width, height, {
    colorSpace: NoColorSpace, generateMipmaps: true, minFilter: LinearMipmapLinearFilter, depthBuffer: false,
    wrapS: RepeatWrapping, wrapT: RepeatWrapping, anisotropy: 8,
  });
  const mask = (value: Value) => {
    const from = found[value]?.from;
    const all = new Vector4();
    return from ? all.setComponent(from[1], 1) : all;
  };
  const material = new ShaderMaterial({
    blending: NoBlending,
    depthTest: false,
    toneMapped: false,
    vertexShader: "varying vec2 at; void main() { at = uv; gl_Position = vec4(position.xy, 0.0, 1.0); }",
    fragmentShader: PACK,
    uniforms: {
      occlusion: { value: found.occlusion?.texture ?? null },
      roughness: { value: found.roughness?.texture ?? null },
      metallic: { value: found.metallic?.texture ?? null },
      occlusionFrom: { value: mask("occlusion") },
      roughnessFrom: { value: mask("roughness") },
      metallicFrom: { value: mask("metallic") },
      inverted: { value: (["occlusion", "roughness", "metallic"] as const).map((value) => (found[value]?.from[2] ? 1 : 0)) },
      plain: { value: [1, 1, 1] },
    },
  });
  const quad = new Mesh(new PlaneGeometry(2, 2), material);
  quad.frustumCulled = false;
  const before = renderer.getRenderTarget();
  renderer.setRenderTarget(target);
  renderer.render(quad, new OrthographicCamera());
  renderer.setRenderTarget(before);
  quad.geometry.dispose();
  material.dispose();
  return target;
}

/** Makes a material out of texture maps, however they are packed. */
export async function buildMaterial(renderer: WebGLRenderer, parts: MaterialParts): Promise<{ material: MeshStandardMaterial; lost: string[] }> {
  const loader = new TextureLoader();
  const lost: string[] = [];
  const loaded = new Map<MapKind, Texture>();
  await Promise.all(
    parts.maps.map(async ({ map, url, scale }) => {
      try {
        const texture = await loader.loadAsync(url);
        texture.wrapS = texture.wrapT = RepeatWrapping;
        texture.anisotropy = 8;
        if (scale) texture.repeat.set(...scale);
        loaded.set(map, texture);
      } catch {
        lost.push(url);
      }
    }),
  );
  const used = new Set<Texture>();
  const use = (...kinds: MapKind[]) => {
    const texture = kinds.map((kind) => loaded.get(kind)).find(Boolean) ?? null;
    if (texture) used.add(texture);
    return texture;
  };
  const inColor = (texture: Texture | null) => {
    if (texture) texture.colorSpace = SRGBColorSpace;
    return texture;
  };

  const map = inColor(use("baseColor"));
  const emissiveMap = inColor(use("emission"));
  const normalMap = use("normalGl", "normal", "normalDx");
  const material = new MeshStandardMaterial({
    side: DoubleSide,
    map,
    normalMap,
    emissiveMap,
    emissive: emissiveMap ? 0xffffff : 0x000000,
    alphaMap: use("opacity"),
    roughness: 1 - (parts.smoothness ?? 0.35),
    metalness: parts.metallic ?? 0,
  });
  // DirectX has green pointing down.
  if (normalMap && normalMap === loaded.get("normalDx")) material.normalScale.y = -1;
  if (parts.color) {
    const [red, green, blue, alpha] = parts.color;
    material.color = new Color().setRGB(red, green, blue, SRGBColorSpace);
    if (parts.transparent) material.opacity = alpha;
  }
  material.transparent = Boolean(parts.transparent);
  if (parts.cutoff != null) material.alphaTest = parts.cutoff;
  else if (material.alphaMap) material.alphaTest = 0.5;

  const found: Partial<Record<Value, { texture: Texture; from: Where }>> = {};
  for (const value of ["occlusion", "roughness", "metallic"] as const) {
    const from = SOURCES[value].find(([kind]) => loaded.has(kind));
    if (from) found[value] = { texture: loaded.get(from[0])!, from };
  }
  if (Object.keys(found).length > 0) {
    const packed = pack(renderer, found);
    const { texture } = packed;
    texture.repeat.copy(Object.values(found)[0].texture.repeat);
    if (found.occlusion) material.aoMap = texture;
    if (found.roughness) material.setValues({ roughnessMap: texture, roughness: 1 });
    if (found.metallic) material.setValues({ metalnessMap: texture, metalness: 1 });
    material.addEventListener("dispose", () => packed.dispose());
  }
  // What was packed, and what nothing uses, is not needed any more.
  for (const texture of loaded.values()) {
    if (used.has(texture)) continue;
    (texture.image as ImageBitmap | undefined)?.close?.();
    texture.dispose();
  }
  return { material, lost };
}
