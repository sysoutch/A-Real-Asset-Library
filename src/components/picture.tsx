import { LinkBreak } from "@phosphor-icons/react";
import { useEffect, useState } from "react";
import { pictureOf, pictureOfFile, type Asset, type TextureMap } from "@/lib/api";
import { colorOf, KIND_INFO } from "@/lib/kinds";
import { cn } from "@/lib/utils";
import { useLibraries } from "@/stores/libraries";
import { wantPicture } from "@/viewer/previews";

/** Files that no picture can be made of, so that nobody asks twice. */
const failed = new Set<string>();
/** After a scan it is worth another try: a disk may be back. */
export const tryPicturesAgain = () => failed.clear();
/** Tiles that only fly by while scrolling do not ask for a picture. */
const SETTLED = 70;
/** Up to this many pixels a picture is likely pixel art or data, where each pixel should be seen. */
const TINY = 64;

interface Props {
  asset: Asset;
  side: 320 | 1280;
  /** How large the icon is where there is no picture. */
  icon?: number;
  className?: string;
  /** One of its textures instead of the main one. */
  texture?: TextureMap;
  /** The file is there, but no picture could be made of it. */
  onFail?: () => void;
}

/** The picture of an asset, or the sign of its category. */
export function Picture({ asset, side, icon = 40, className, texture, onFail }: Props) {
  // The picture of a model may not be made yet. Then it is asked for a second time.
  // Both are the address that they are about: a model that is turned has a new one.
  const [madeOf, setMade] = useState("");
  const [askedFor, setAsked] = useState("");
  const plain = texture ? pictureOfFile(texture, side) : pictureOf(asset, side);
  const made = madeOf === plain;
  const asked = askedFor === plain;
  const source = made ? `${plain}&made` : plain;
  const { width, height } = texture ?? asset;
  const possible = asset.picture && !failed.has(source);
  const [settled, setSettled] = useState(false);
  // The address that was loaded or failed last, so a new one starts from nothing.
  const [loaded, setLoaded] = useState("");
  const [broken, setBroken] = useState("");

  useEffect(() => {
    const timer = setTimeout(() => setSettled(true), SETTLED);
    return () => clearTimeout(timer);
  }, []);

  useEffect(() => {
    if (!asked) return;
    return wantPicture(asset, (worked) => {
      if (worked) return setMade(plain);
      failed.add(plain);
      setBroken(plain);
      onFail?.();
    });
    // The rest of the asset does not change what it looks like.
  }, [asked, plain]);

  const version = useLibraries((now) => now.version);
  useEffect(() => setBroken(""), [version]);
  const known = failed.has(source);
  useEffect(() => {
    if (known) onFail?.();
    // Only when the picture is another one, not when the callback is.
  }, [known, source]);

  if (!possible || broken === source) {
    const { icon: Sign } = KIND_INFO[asset.kind];
    return (
      <div className={cn("flex size-full flex-col items-center justify-center gap-1.5", className)}>
        {asset.missing && side === 320 ? (
          <LinkBreak size={icon} weight="duotone" className="text-ink-3" />
        ) : (
          <Sign size={icon} weight="duotone" style={{ color: colorOf(asset.kind) }} />
        )}
      </div>
    );
  }
  // The picture gets its own shape, so that the checkers are only behind it and not beside it.
  const shape =
    width && height
      ? { aspectRatio: `${width} / ${height}`, width: `min(100cqw, 100cqh * ${width / height})` }
      : { width: "100%", height: "100%" };
  const tiny = Math.max(width ?? TINY + 1, height ?? 0) <= TINY;
  const { icon: Sign } = KIND_INFO[asset.kind];
  return (
    <div className={cn("relative flex size-full items-center justify-center [container-type:size]", className)}>
      {asked && loaded !== source && <Sign size={icon} weight="duotone" className="absolute text-ink-3 opacity-40" />}
      {settled && (
        <img
          src={source}
          alt=""
          draggable={false}
          onLoad={() => setLoaded(source)}
          onError={() => {
            if (asset.solid && !made && !asset.missing) return setAsked(plain);
            failed.add(source);
            setBroken(source);
            onFail?.();
          }}
          style={shape}
          className={cn(
            "min-h-px min-w-px object-contain transition-opacity duration-150",
            tiny && "[image-rendering:pixelated]",
            loaded === source ? "opacity-100" : "opacity-0",
            // A model stands free. Holes in a texture should be seen.
            !asset.solid && loaded === source && "checkered",
          )}
        />
      )}
    </div>
  );
}

