const UNITS: [Intl.RelativeTimeFormatUnit, number][] = [
  ["year", 365 * 24 * 3600],
  ["month", 30 * 24 * 3600],
  ["week", 7 * 24 * 3600],
  ["day", 24 * 3600],
  ["hour", 3600],
  ["minute", 60],
];
const format = new Intl.RelativeTimeFormat("en", { numeric: "auto" });

// How long before `now` the ISO time `at` was, in the largest whole unit: "2 hours ago", "yesterday", "last week".
export function updatedAgo(at: string, now: number) {
  const seconds = (now - Date.parse(at)) / 1000;
  // Minutes are the smallest unit, so anything shorter, or in the future, reads "this minute".
  const [unit, size] = UNITS.find(([unit, size]) => seconds >= size || unit === "minute") as [Intl.RelativeTimeFormatUnit, number];
  return format.format(-Math.max(0, Math.floor(seconds / size)), unit);
}
