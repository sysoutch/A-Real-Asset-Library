import { ImageLoader } from "three";

/** Larger ones only fill the memory of the graphics card. */
const MOST_PIXELS = 4096;

/**
 * Lets every loader of three.js decode its pictures away from the window, and also
 * in a worker, where there is no `<img>`.
 */
export function decodeAside() {
  ImageLoader.prototype.load = function (this: ImageLoader, url, onLoad, _onProgress, onError) {
    const address = this.manager.resolveURL(`${this.path ?? ""}${url}`);
    this.manager.itemStart(address);
    fetch(address)
      .then((answer) => {
        if (!answer.ok) throw new Error(`No picture at ${address}`);
        return answer.blob();
      })
      .then(async (blob) => {
        // The graphics card ignores `flipY` for bitmaps, so they are turned here.
        const options: ImageBitmapOptions = { imageOrientation: "flipY", premultiplyAlpha: "none", colorSpaceConversion: "none" };
        const bitmap = await createImageBitmap(blob, options);
        const scale = MOST_PIXELS / Math.max(bitmap.width, bitmap.height);
        if (scale >= 1) return bitmap;
        const small = await createImageBitmap(bitmap, {
          premultiplyAlpha: "none", colorSpaceConversion: "none", resizeQuality: "medium",
          resizeWidth: Math.round(bitmap.width * scale), resizeHeight: Math.round(bitmap.height * scale),
        });
        bitmap.close();
        return small;
      })
      .then((bitmap) => onLoad?.(bitmap as unknown as HTMLImageElement))
      .catch((error: unknown) => {
        onError?.(error);
        this.manager.itemError(address);
      })
      .finally(() => this.manager.itemEnd(address));
    // Loaders only use what they get in the callback.
    return undefined as unknown as HTMLImageElement;
  };
}
