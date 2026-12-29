/** Makes the missing pictures of models, those that are on screen first. */
import { api, modelUrl, type Asset } from "@/lib/api";
import { dressesOf } from "./dresses";
import type { Answer, Wish } from "./worker";

/** A model that takes longer is most likely broken. */
const PATIENCE = 60_000;
const TOO_LONG = "It took too long.";
/** Larger files wait until somebody opens them in the viewer. */
const MOST_BYTES = 400 * 1024 * 1024;
/** A worker starts afresh after so many, so that no memory gets lost in it. */
const LIFETIME = 150;
const WORKERS = navigator.hardwareConcurrency >= 8 ? 2 : 1;

/** Whether workers can draw here. Nobody knows before one has: WebKit on Linux has them, but without 3D. */
let workersDraw: boolean | null = null;

type Ask = { asset: Asset; tell: Set<(worked: boolean) => void> };

const waiting = new Map<number, Ask>();
let busy = 0;
const idle: { worker: Worker; age: number }[] = [];

function start() {
  return { worker: new Worker(new URL("./worker.ts", import.meta.url), { type: "module" }), age: 0 };
}

async function inWorker(wish: Wish): Promise<Answer> {
  let own: ReturnType<typeof start>;
  try {
    own = idle.pop() ?? start();
  } catch (error) {
    return { error: String(error) };
  }
  own.age += 1;
  let keep = false;
  try {
    return await new Promise<Answer>((resolve) => {
      const timer = setTimeout(() => resolve({ error: TOO_LONG }), PATIENCE);
      own.worker.onmessage = ({ data }: MessageEvent<Answer>) => {
        keep = own.age < LIFETIME;
        clearTimeout(timer);
        resolve(data);
      };
      own.worker.onerror = (event) => {
        clearTimeout(timer);
        resolve({ error: event.message || "The viewer stopped." });
      };
      own.worker.postMessage(wish);
    });
  } finally {
    if (keep) idle.push(own);
    else own.worker.terminate();
  }
}

let last: Promise<unknown> = Promise.resolve();

/** One after the other, because all of them stand in the same scene. */
function inWindow(wish: Wish): Promise<Answer> {
  const answer = last.then(() => takeInWindow(wish));
  last = answer.catch(() => {});
  return answer;
}

async function takeInWindow(wish: Wish): Promise<Answer> {
  const [{ takeStill }, { decodeAside }] = await Promise.all([import("./still"), import("./images")]);
  decodeAside();
  return takeStill(wish.url, wish.format, wish.dresses, wish.turned).catch((error: unknown) => ({ error: String(error) }));
}

async function take(wish: Wish): Promise<Answer> {
  // Only the window can read XML.
  if (wish.format === "dae" || workersDraw === false) return inWindow(wish);
  const answer = await inWorker(wish);
  if (!("error" in answer)) workersDraw = true;
  if (workersDraw || !("error" in answer) || answer.error === TOO_LONG) return answer;
  // It may be the file or the worker. If the window can do it, it was the worker.
  const second = await inWindow(wish);
  if ("error" in second) return second;
  console.info(`Pictures of models are made in the window: ${answer.error}`);
  workersDraw = false;
  return second;
}

async function make(asset: Asset): Promise<boolean> {
  const state = await api.modelPicture(asset.id);
  if (state !== "notYet") return state === "there";
  if (asset.size > MOST_BYTES) return false;
  const wish = { url: modelUrl(asset), format: asset.format, dresses: await dressesOf(asset), turned: asset.turned };
  const answer = await take(wish);
  if ("error" in answer) {
    console.info(`No picture of ${asset.path}: ${answer.error}`);
    await api.keepModelPicture(asset, new ArrayBuffer(0), null, answer.error);
    return false;
  }
  await api.keepModelPicture(asset, answer.picture, answer.measured);
  return true;
}

function next() {
  while (busy < WORKERS && waiting.size > 0) {
    // The last one that was asked for is where the user is now.
    const [id, ask] = [...waiting].at(-1)!;
    waiting.delete(id);
    busy += 1;
    void make(ask.asset)
      .catch(() => false)
      .then((worked) => ask.tell.forEach((tell) => tell(worked)))
      .finally(() => {
        busy -= 1;
        next();
      });
  }
}

/** Asks for the picture of a model. Call what comes back if nobody needs it any more. */
export function wantPicture(asset: Asset, tell: (worked: boolean) => void): () => void {
  const ask = waiting.get(asset.id) ?? { asset, tell: new Set() };
  // It may have been turned since it was asked for.
  ask.asset = asset;
  ask.tell.add(tell);
  waiting.delete(asset.id);
  waiting.set(asset.id, ask);
  next();
  return () => {
    ask.tell.delete(tell);
    if (ask.tell.size === 0 && waiting.get(asset.id) === ask) waiting.delete(asset.id);
  };
}
