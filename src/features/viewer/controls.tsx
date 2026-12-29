import {
  ArrowBendUpRight, ArrowsClockwise, Bone, CornersOut, Cube, Cylinder, GridNine, Pause, Play, Polygon, Sphere, Square, SunHorizon,
} from "@phosphor-icons/react";
import { useEffect, useState, type ReactNode } from "react";
import { Button } from "@/components/ui/button";
import { Choice, Slider, Switch } from "@/components/ui/controls";
import { Menu, MenuCheck } from "@/components/ui/menu";
import { Popover } from "@/components/ui/popover";
import { Tooltip } from "@/components/ui/tooltip";
import { api, pictureOf, type Asset } from "@/lib/api";
import { cn } from "@/lib/utils";
import { useViewer } from "@/stores/viewer";
import type { Playing, Shade, Shape, Stage } from "@/viewer/stage";

const SHADES: { value: Shade; label: string }[] = [
  { value: "material", label: "Material" },
  { value: "clay", label: "Clay" },
  { value: "normals", label: "Normals" },
  { value: "uv", label: "UV" },
];
const SHAPES: { value: Shape; label: string; icon: ReactNode }[] = [
  { value: "sphere", label: "Sphere", icon: <Sphere size={15} /> },
  { value: "cube", label: "Cube", icon: <Cube size={15} /> },
  { value: "cylinder", label: "Cylinder", icon: <Cylinder size={15} /> },
  { value: "plane", label: "Plane", icon: <Square size={15} /> },
];
/** More than that, nobody looks through in such a small list. */
const MOST_LIGHTS = 60;

/** Twice as wide as high, which shows every direction. Skies in the shape of a cross are not. */
const allAround = ({ width, height }: Asset) => Boolean(width && height && Math.abs(width / height - 2) < 0.02);

function Toggle({ on, label, children, onClick }: { on?: boolean; label: string; children: ReactNode; onClick: () => void }) {
  return (
    <Tooltip text={label}>
      <Button variant="ghost" size="icon" aria-label={label} aria-pressed={on} onClick={onClick}>{children}</Button>
    </Tooltip>
  );
}

function Row({ label, end, children }: { label: string; end?: string; children: ReactNode }) {
  return (
    <div className="flex h-8 items-center gap-3 px-4">
      <span className="w-20 shrink-0 text-ink-2">{label}</span>
      {children}
      {end && <span className="data w-10 text-right text-ink-3">{end}</span>}
    </div>
  );
}

/** Where the light comes from. */
function Light({ fixed }: { fixed: boolean }) {
  const now = useViewer();
  const [lights, setLights] = useState<Asset[]>([]);
  useEffect(() => {
    let current = true;
    void api
      .assetIds({ kind: "hdri" }, "name", false)
      .then((ids) => api.assets(ids.slice(0, MOST_LIGHTS)))
      .then((found) => current && setLights(found.filter((asset) => asset.picture && !asset.missing && allAround(asset))), () => {});
    return () => void (current = false);
  }, []);
  const pictures = fixed || now.light !== null;
  return (
    <Popover label="Light" align="center" className="w-[320px] py-2" trigger={<Button variant="ghost" size="sm" aria-label="Light"><SunHorizon size={16} /><span className="hidden @xl:inline">Light</span></Button>}>
      {!fixed && (
        <div className="grid max-h-[216px] grid-cols-3 gap-1.5 overflow-y-auto px-4 pt-2 pb-2">
          <LightTile on={now.light === null} name="Studio" onClick={() => now.set({ light: null })}>
            <span className="block size-full bg-[radial-gradient(circle_at_35%_25%,#fff,#9b9a97_45%,#4b4a49)]" />
          </LightTile>
          {lights.map((light) => (
            <LightTile key={light.id} on={now.light === light.id} name={light.name} onClick={() => now.set({ light: light.id })}>
              <img src={pictureOf(light, 320)} alt="" draggable={false} className="size-full object-cover" />
            </LightTile>
          ))}
        </div>
      )}
      <Row label="Brightness" end={`${Math.round(now.brightness * 100)}%`}>
        <Slider label="Brightness" className="flex-1" min={0.1} max={3} step={0.05} value={now.brightness} onChange={(brightness) => now.set({ brightness })} />
      </Row>
      <Row label="Turn" end={`${now.turn}°`}>
        <Slider label="Turn the light" className="flex-1" min={0} max={360} step={5} value={now.turn} onChange={(turn) => now.set({ turn })} />
      </Row>
      <div className={cn("flex h-8 items-center justify-between px-4", !pictures && "opacity-45")}>
        <label htmlFor="surroundings" className="text-ink-2">Show it behind</label>
        <Switch id="surroundings" checked={fixed ? now.sky : pictures && now.surroundings} onChange={(on) => pictures && now.set(fixed ? { sky: on } : { surroundings: on })} />
      </div>
    </Popover>
  );
}

function LightTile({ on, name, children, onClick }: { on: boolean; name: string; children: ReactNode; onClick: () => void }) {
  return (
    <button type="button" aria-pressed={on} title={name} onClick={onClick} className="group min-w-0 rounded-sm p-0.5 text-left">
      <span className={cn("block h-10 overflow-hidden rounded-sm bg-mat", on ? "outline-2 outline-offset-1 outline-chalk" : "group-hover:opacity-85")}>{children}</span>
      <span className={cn("mt-1 block truncate text-xs", on ? "text-ink" : "text-ink-3")}>{name}</span>
    </button>
  );
}

function Movement({ stage, playing }: { stage: Stage; playing: Playing }) {
  const clip = playing.clips[playing.clip];
  if (!clip) return null;
  const seconds = (time: number) => time.toFixed(1);
  return (
    <div className="flex min-w-0 items-center gap-2 rounded-lg bg-raised px-1.5 py-1 shadow-[0_0_0_1px_var(--line),var(--shade)]">
      <Toggle label={playing.running ? "Pause" : "Play"} onClick={() => stage.run(!playing.running)}>
        {playing.running ? <Pause size={15} weight="fill" /> : <Play size={15} weight="fill" />}
      </Toggle>
      {playing.clips.length > 1 ? (
        <Menu trigger={<Button variant="ghost" size="sm" className="max-w-56"><span className="truncate">{clip.name || "Animation"}</span></Button>}>
          {playing.clips.map((one, index) => (
            <MenuCheck key={index} checked={index === playing.clip} end={`${seconds(one.seconds)} s`} onSelect={() => stage.play(index)}>
              {one.name || `Animation ${index + 1}`}
            </MenuCheck>
          ))}
        </Menu>
      ) : (
        <span className="max-w-56 truncate px-1 text-ink-2">{clip.name || "Animation"}</span>
      )}
      <Slider label="Time" className="w-40 @3xl:w-64" min={0} max={Math.max(clip.seconds, 0.01)} step={0.01} value={Math.min(playing.time, clip.seconds)} onChange={(time) => stage.seek(time)} />
      <span className="data w-20 shrink-0 pr-1.5 text-right text-ink-3">{seconds(playing.time)} / {seconds(clip.seconds)} s</span>
    </div>
  );
}

interface Props {
  stage: Stage;
  playing: Playing;
  sort: "model" | "material" | "light";
  hasBones: boolean;
  /** There is something with a surface, not only bones. */
  hasBody: boolean;
  /** The file does not say where up is. */
  loose: boolean;
  /** It is shown from its other side. */
  turned: boolean;
  onTurn: () => void;
}

/** What can be changed about the view, at the bottom of it. */
export function Controls({ stage, playing, sort, hasBones, hasBody, loose, turned, onTurn }: Props) {
  const now = useViewer();
  return (
    <div className="pointer-events-none absolute inset-x-0 bottom-5 flex flex-col items-center gap-2 px-4 [&>*]:pointer-events-auto">
      <Movement stage={stage} playing={playing} />
      <div className="flex max-w-full items-center gap-1 rounded-lg bg-raised p-1 shadow-[0_0_0_1px_var(--line),var(--shade)]">
        {sort === "material" && (
          <>
            <Choice compact label="Shape" value={now.shape} options={SHAPES} onChange={(shape) => now.set({ shape })} />
            <Slider label="How often it repeats" className="mx-2 w-20" min={1} max={8} step={1} value={now.repeats} onChange={(repeats) => now.set({ repeats })} />
            <span className="data w-6 text-ink-3">{now.repeats}×</span>
          </>
        )}
        {hasBody && sort === "model" && <Choice label="Show as" value={now.shade} options={SHADES} onChange={(shade) => now.set({ shade })} />}
        {hasBody && sort !== "light" && (
          <>
            <span className="mx-1 h-4 w-px bg-line" />
            <Toggle on={now.wire} label="Wireframe (W)" onClick={() => now.set({ wire: !now.wire })}><Polygon size={16} /></Toggle>
          </>
        )}
        {hasBones && <Toggle on={now.bones} label="Skeleton (B)" onClick={() => now.set({ bones: !now.bones })}><Bone size={16} /></Toggle>}
        {loose && <Toggle label="Turn upright" onClick={() => stage.tip()}><ArrowBendUpRight size={16} /></Toggle>}
        {sort === "model" && <Toggle on={turned} label="Turn around (T)" onClick={onTurn}><ArrowsClockwise size={16} /></Toggle>}
        <Toggle on={now.grid} label="Grid (G)" onClick={() => now.set({ grid: !now.grid })}><GridNine size={16} /></Toggle>
        <Light fixed={sort === "light"} />
        <span className="mx-1 h-4 w-px bg-line" />
        <Toggle label="Show all of it (F)" onClick={stage.fit}><CornersOut size={16} /></Toggle>
      </div>
    </div>
  );
}
