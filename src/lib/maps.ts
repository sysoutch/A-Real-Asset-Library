import type { MapKind } from "./api";

/** The names of texture maps, in the order in which they are shown. */
export const MAP_NAMES: Record<MapKind, string> = {
  baseColor: "Base color",
  normalGl: "Normal, OpenGL",
  normalDx: "Normal, DirectX",
  normal: "Normal",
  roughness: "Roughness",
  glossiness: "Glossiness",
  metallic: "Metallic",
  specular: "Specular",
  occlusion: "Ambient occlusion",
  height: "Height",
  emission: "Emission",
  opacity: "Opacity",
  orm: "Occlusion, roughness, metallic",
  rma: "Roughness, metallic, occlusion",
  mra: "Metallic, roughness, occlusion",
  srm: "Specular, roughness, metallic",
  metallicRoughness: "Metallic and roughness (glTF)",
  maskMap: "Mask map (Unity HDRP)",
  metallicSmoothness: "Metallic and smoothness",
  specularSmoothness: "Specular and smoothness",
};

/** One kind of map in one picture. */
export const SIMPLE_MAPS: MapKind[] = [
  "baseColor", "normal", "normalGl", "normalDx", "roughness", "glossiness", "metallic", "specular", "occlusion",
  "height", "emission", "opacity",
];
/** Several in one picture, each in a color channel of its own. */
export const PACKED_MAPS: MapKind[] = [
  "orm", "rma", "mra", "srm", "metallicRoughness", "maskMap", "metallicSmoothness", "specularSmoothness",
];

/** What a material can be filtered by. Packed maps count for what is in them. */
export const FILTER_MAPS: { map: MapKind; label: string }[] = [
  { map: "normal", label: "Normal" },
  { map: "roughness", label: "Roughness" },
  { map: "metallic", label: "Metallic" },
  { map: "occlusion", label: "Occlusion" },
  { map: "height", label: "Height" },
  { map: "emission", label: "Emission" },
  { map: "opacity", label: "Opacity" },
];
