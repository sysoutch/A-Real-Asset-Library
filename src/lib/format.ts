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
