import {
  Cube, FilmSlate, Globe, GridFour, Images, PersonSimpleRun, Sticker, Swatches, Waveform, type Icon,
} from "@phosphor-icons/react";
import type { Kind } from "./api";

export const KIND_INFO: Record<Kind, { one: string; many: string; icon: Icon }> = {
  model: { one: "3D model", many: "3D models", icon: Cube },
  material: { one: "Material", many: "Materials", icon: Swatches },
  texture: { one: "Texture", many: "Textures", icon: GridFour },
  hdri: { one: "HDRI", many: "HDRIs", icon: Globe },
  decal: { one: "Decal", many: "Decals", icon: Sticker },
  scene: { one: "Scene", many: "Scenes", icon: FilmSlate },
  animation: { one: "Animation", many: "Animations", icon: PersonSimpleRun },
  audio: { one: "Audio", many: "Audio", icon: Waveform },
  reference: { one: "Reference", many: "References", icon: Images },
};

export const colorOf = (kind: Kind) => `var(--${kind})`;

/** Formats that a picture can be made of so far. */
const PICTURES = new Set([
  "png", "jpg", "tiff", "exr", "hdr", "tga", "bmp", "webp", "dds", "gif",
]);
export const hasPicture = (format: string) => PICTURES.has(format);
