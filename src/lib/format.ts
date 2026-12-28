const UNITS = ["KB", "MB", "GB", "TB"];

/** 1536 is "1.5 KB". */
export function formatSize(bytes: number): string {
  if (bytes < 1024) return `${bytes} B`;
  let value = bytes;
  let unit = -1;
  // Rounded first, so that nothing says "1024 KB".
  do {
    value /= 1024;
    unit += 1;
  } while (Math.round(value * 10) / 10 >= 1024 && unit < UNITS.length - 1);
  return `${value >= 100 ? Math.round(value) : Number(value.toFixed(1))} ${UNITS[unit]}`;
}

const numbers = new Intl.NumberFormat("en-US");
export const formatCount = (count: number) => numbers.format(count);

/** "1 asset", "2 assets". */
export const countOf = (count: number, one: string, many = `${one}s`) =>
  `${formatCount(count)} ${count === 1 ? one : many}`;

export function formatPixels(width: number | null, height: number | null): string | null {
  return width && height ? `${width} × ${height}` : null;
}

const short = new Intl.NumberFormat("en-US", { notation: "compact", maximumFractionDigits: 1 });
/** 12345 is "12.3K". */
export const formatShort = (count: number) => short.format(count);

/** Meters in the unit that people would use: 0.25 is "25 cm". */
export function formatLength(meters: number): string {
  const [value, unit] =
    meters >= 1000 ? [meters / 1000, "km"] : meters >= 1 ? [meters, "m"] : meters >= 0.01 ? [meters * 100, "cm"] : [meters * 1000, "mm"];
  return `${Number(value.toPrecision(3))} ${unit}`;
}

/** The most telling number of an asset, for where there is only room for one. */
export function formatDetail(asset: { width: number | null; height: number | null; triangles: number | null }): string | null {
  if (asset.triangles !== null) return `${formatShort(asset.triangles)} tris`;
  return formatPixels(asset.width, asset.height);
}

const dates = new Intl.DateTimeFormat(undefined, { dateStyle: "medium", timeStyle: "short" });
const days = new Intl.DateTimeFormat(undefined, { dateStyle: "medium" });
export const formatTime = (time: number) => dates.format(time);
export const formatDay = (time: number) => days.format(time);

export function formatAgo(time: number, now = Date.now()): string {
  const minutes = Math.floor((now - time) / 60_000);
  if (minutes < 1) return "just now";
  if (minutes < 60) return `${countOf(minutes, "minute")} ago`;
  const hours = Math.floor(minutes / 60);
  if (hours < 24) return `${countOf(hours, "hour")} ago`;
  return formatDay(time);
}

/** The last part of a path, or the path itself for "C:\". */
export function lastPart(path: string): string {
  return path.split(/[\\/]/).filter(Boolean).pop() ?? path;
}
