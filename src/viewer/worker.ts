/// <reference lib="webworker" />
/** Takes pictures of models away from the window, so that it stays quick. */
import { decodeAside } from "./images";
import type { Dress } from "./open";
import { takeStill } from "./still";

export type Wish = { url: string; format: string; dresses: Dress[]; turned: boolean };
export type Answer = { picture: ArrayBuffer; measured: import("@/lib/api").Measured } | { error: string };

// The FBX loader asks for the shape of the window if there is a camera in a file.
Object.assign(self, { window: Object.assign(self, { innerWidth: 1, innerHeight: 1 }) });
decodeAside();

self.addEventListener("message", (event: MessageEvent<Wish>) => {
  takeStill(event.data.url, event.data.format, event.data.dresses, event.data.turned).then(
    (still) => self.postMessage(still satisfies Answer, { transfer: [still.picture] }),
    (error: unknown) => self.postMessage({ error: error instanceof Error ? error.message : String(error) } satisfies Answer),
  );
});
