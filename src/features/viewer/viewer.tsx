import { useEffect, useRef, useState } from "react";
import { Button } from "@/components/ui/button";
import { Notice, Spinner } from "@/components/status";
import { attempt, setTurned } from "@/lib/actions";
import { api, fileUrl, lightUrl, messageOf, modelUrl, pictureOfFile, type Asset } from "@/lib/api";
import { countOf, formatLength } from "@/lib/format";
import { useViewer } from "@/stores/viewer";
import { decodeAside } from "@/viewer/images";
import { dressesOf } from "@/viewer/dresses";
import { reasonOf } from "@/viewer/open";
import { Stage, type Playing } from "@/viewer/stage";
import { Controls } from "./controls";

decodeAside();

/** What a graphics card shows of a texture is not better with more pixels than that. */
const ENOUGH = 2048;
/** Formats that the window decodes by itself. */
const OWN = /\.(png|jpe?g|webp)$/i;
const NO_PARTS = { bones: 0, meshes: 0 };
/** Formats without a word on which way is up. */
const LOOSE = new Set(["stl", "ply", "obj"]);
const RESTING: Playing = { clips: [], clip: 0, time: 0, running: false };

async function showMaterial(stage: Stage, asset: Asset): Promise<string[]> {
  const { textures } = await api.assetDetails(asset.id);
  const { shape, repeats } = useViewer.getState();
  const maps = textures.filter((texture) => !texture.missing).map((texture) => ({
    map: texture.map,
    url:
      OWN.test(texture.path) && Math.max(texture.width ?? 0, texture.height ?? 0) <= ENOUGH
        ? fileUrl(asset.rootId, texture.path)
        : pictureOfFile(texture, ENOUGH),
  }));
  await stage.showMaterial({ maps }, shape, repeats);
  return textures.filter((texture) => texture.missing).map((texture) => texture.path);
}

type State = { is: "loading" | "ready" } | { is: "broken"; why: string };

/** Models, materials and light, to turn around and look at. */
export function Viewer({ asset }: { asset: Asset }) {
  const place = useRef<HTMLDivElement>(null);
  const [stage, setStage] = useState<Stage | null>(null);
  const [state, setState] = useState<State>({ is: "loading" });
  const [lost, setLost] = useState<string[]>([]);
  const [playing, setPlaying] = useState(RESTING);
  const [{ bones, meshes }, setParts] = useState(NO_PARTS);
  const [lighting, setLighting] = useState(false);
  const look = useViewer();
  const sort = asset.solid ? "model" : asset.maps > 0 ? "material" : "light";

  useEffect(() => {
    let own: Stage;
    try {
      own = new Stage(place.current!);
    } catch {
      setState({ is: "broken", why: "The graphics card of this computer cannot show 3D here. Its driver may need an update." });
      return;
    }
    own.onPlay = setPlaying;
    setStage(own);
    return () => own.dispose();
  }, []);

  useEffect(() => {
    if (!stage) return;
    let current = true;
    setState({ is: "loading" });
    setLost([]);
    setParts(NO_PARTS);
    const show = async () => {
      if (sort === "model") {
        const opened = await stage.showModel(modelUrl(asset), asset.format, await dressesOf(asset), asset.turned);
        if (current && opened) {
          setLost(opened.lost);
          setParts(opened.measured);
        }
      } else if (sort === "material") {
        const missing = await showMaterial(stage, asset);
        if (current) setLost(missing);
      } else stage.showBalls();
      if (current) setState({ is: "ready" });
    };
    show().catch((error: unknown) => current && setState({ is: "broken", why: error instanceof Error ? reasonOf(error) : messageOf(error) }));
    return () => void (current = false);
  }, [stage, asset.id, asset.modified]);

  // Also once it is open, because it may have been turned meanwhile.
  useEffect(() => {
    if (state.is === "ready") stage?.turnAround(asset.turned);
  }, [stage, state, asset.turned]);

  useEffect(() => stage?.setLook({ ...look, surroundings: sort === "light" ? look.sky : look.surroundings }), [stage, look, sort]);
  useEffect(() => {
    if (sort === "material") stage?.reshape(look.shape, look.repeats);
  }, [stage, look.shape, look.repeats]);

  const light = sort === "light" ? asset.id : look.light;
  useEffect(() => {
    if (!stage) return;
    const from = async () => {
      if (light === null) return stage.setLight(null);
      const [found] = sort === "light" ? [asset] : await api.assets([light]);
      // The library that it was in may be gone.
      if (!found) return useViewer.getState().set({ light: null });
      await stage.setLight(lightUrl(found));
    };
    let current = true;
    setLighting(light !== null);
    void attempt(from).finally(() => current && setLighting(false));
    return () => void (current = false);
  }, [stage, light]);

  useEffect(() => {
    if (!stage) return;
    const onKey = (event: KeyboardEvent) => {
      if (event.ctrlKey || event.altKey || event.metaKey || event.target instanceof HTMLInputElement) return;
      const { wire, grid, bones, set } = useViewer.getState();
      const key = event.key.toLowerCase();
      if (key === "f") stage.fit();
      else if (key === "w") set({ wire: !wire });
      else if (key === "g") set({ grid: !grid });
      else if (key === "b") set({ bones: !bones });
      else if (key === "t" && sort === "model") void setTurned(asset.id, !asset.turned);
      else return;
      event.preventDefault();
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [stage, sort, asset.id, asset.turned]);

  const square = state.is === "ready" && look.grid && sort === "model" ? stage?.square : undefined;
  return (
    <div className="@container relative size-full">
      <div ref={place} aria-label={`3D view of ${asset.name}`} className="absolute inset-0" />
      {state.is === "loading" && (
        <div className="absolute inset-0 flex items-center justify-center gap-2 bg-ground text-ink-2"><Spinner /> Opening {asset.name}</div>
      )}
      {state.is === "broken" && (
        <div className="absolute inset-0 flex items-center justify-center bg-ground p-6">
          <div className="max-w-md">
            <h2 className="text-lg font-semibold">This file cannot be shown</h2>
            <p className="mt-1 text-ink-2 select-text">{state.why}</p>
            <Button className="mt-4" onClick={() => void attempt(() => api.openFile(asset.id))}>Open in its program</Button>
          </div>
        </div>
      )}
      {state.is === "ready" && lost.length > 0 && (
        <div className="absolute top-1 left-5 max-w-80" title={lost.join("\n")}>
          <Notice tone="warn">{countOf(lost.length, "file")} not found: {lost.slice(0, 2).map((path) => path.split("/").pop()).join(", ")}{lost.length > 2 ? "…" : ""}</Notice>
        </div>
      )}
      {state.is === "ready" && lighting && (
        <div className="absolute top-1 right-5 flex items-center gap-2 rounded-md bg-raised px-3 py-2 text-ink-2"><Spinner /> Loading the light</div>
      )}
      {square && (
        <p className="data absolute bottom-5 left-5 hidden text-xs text-ink-3 @4xl:block">
          One square is {square.inMeters ? formatLength(square.width) : `${square.width} ${square.width === 1 ? "unit" : "units"}`}
        </p>
      )}
      {state.is === "ready" && stage && <Controls stage={stage} playing={playing} sort={sort} hasBones={bones > 0 && meshes > 0} hasBody={sort !== "model" || meshes > 0} loose={LOOSE.has(asset.format)} turned={asset.turned} onTurn={() => void setTurned(asset.id, !asset.turned)} />}
    </div>
  );
}
