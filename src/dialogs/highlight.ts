export const isArrowKey = (key: string) => key === "ArrowDown" || key === "ArrowUp";

// The highlighted option after an arrow key: down stops at the last of `count` options, and up from the first goes back
// to -1, the typed text.
export function stepHighlight(active: number, key: string, count: number) {
  return key === "ArrowDown" ? Math.min(active + 1, count - 1) : Math.max(active - 1, -1);
}
