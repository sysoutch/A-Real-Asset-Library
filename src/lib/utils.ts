import { clsx, type ClassValue } from "clsx";
import { extendTailwindMerge } from "tailwind-merge";

const merge = extendTailwindMerge({});

export function cn(...classes: ClassValue[]) {
  return merge(clsx(classes));
}

export function clamp(value: number, least: number, most: number) {
  return Math.min(Math.max(value, least), most);
}
