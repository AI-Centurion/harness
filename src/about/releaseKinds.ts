import { type NoteItem } from "./types";

type Kind = "bug" | "feature" | "chore";
// An item is a pull request title: its Conventional Commit prefix's kind and the title without it. Any prefix but fix
// and feat is a chore. Null for titles with no prefix: the dialogs do not show those.
export function kindOf(item: string): { kind: Kind; text: string } | null {
  const m = /^(\w+)(?:\([^)]*\))?!?:\s*(.*)$/.exec(item);
  return m && { kind: m[1] === "fix" ? "bug" : m[1] === "feat" ? "feature" : "chore", text: m[2] };
}
export const isBreaking = (item: string) => /^\w+(?:\([^)]*\))?!:/.test(item) || item.includes("BREAKING CHANGE");

type Columns = Record<Kind, NoteItem[]>;

// For the About dialog: items sorted into their columns, in the order given.
export function byKind(items: NoteItem[]): Columns {
  const c: Columns = { feature: [], bug: [], chore: [] };
  for (const item of items) {
    const k = kindOf(item.text)?.kind;
    if (k) c[k].push(item);
  }
  return c;
}
