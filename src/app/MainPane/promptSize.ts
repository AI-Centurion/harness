// What a new queue worker starts with, as the back end counts it (queue/prompt_size.rs), and how the donut shows it.

// One file or piece of text a new worker starts with: its name, size in bytes and line count.
export type PromptSource = { name: string; bytes: number; lines: number };

// One KB, for both the sizes shown and the thresholds.
export const KB = 1024;
// The ring is full from this size, and red.
export const FULL_BYTES = 40 * KB;
// Amber from this size.
export const AMBER_BYTES = 20 * KB;

export type PromptSizeLevel = "green" | "amber" | "red";

export function promptSizeLevel(bytes: number): PromptSizeLevel {
  if (bytes >= FULL_BYTES) return "red";
  return bytes >= AMBER_BYTES ? "amber" : "green";
}

// "512 B" under a KB, "1.5 KB" under 10 KB, else whole KB: "16 KB".
export function formatSize(bytes: number): string {
  if (bytes < KB) return `${bytes} B`;
  const kb = bytes / KB;
  return kb < 10 ? `${kb.toFixed(1).replace(/\.0$/, "")} KB` : `${Math.round(kb)} KB`;
}

// A line count that fits inside the ring: up to four digits as they are, then thousands, such as "12k".
export function ringLines(lines: number): string {
  return lines < 10_000 ? String(lines) : `${Math.floor(lines / 1000)}k`;
}

export function totals(sources: PromptSource[]) {
  return sources.reduce((t, s) => ({ bytes: t.bytes + s.bytes, lines: t.lines + s.lines }), { bytes: 0, lines: 0 });
}
