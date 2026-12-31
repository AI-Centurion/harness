import { baseName } from "../util";
import { type Nestable, type Nested } from "./nestPrs";

// A top pull request and those nested under it.
export type Chain<T> = Nested<T>[];
// Chains joined by files they change: `text` is the line over them, `files` every path two or more of them change.
export type Overlap = { text: string; files: string[] };

const listPaths = <T extends Nestable>(chain: Chain<T>) => new Set(chain.flatMap((r) => r.pr.files ?? []));

// The line over a set, such as "Both change vercel.json".
function describeOverlap<T extends Nestable>(chains: Chain<T>[], files: string[]) {
  const names = `${baseName(files[0])}${files.length > 1 ? ` and ${files.length - 1} more file${files.length > 2 ? "s" : ""}` : ""}`;
  const open = chains.flat().filter((r) => r.pr.state !== "MERGED");
  if (!open.every((r) => files.every((f) => r.pr.files?.includes(f)))) return `Overlap in ${names}`;
  return `${open.length === 2 ? "Both" : `All ${open.length}`} change ${names}`;
}

// The chains of one repository split into those that change no file another one changes, and the sets of those that do.
// Sets are connected: with A and B changing one file, and B and C another, all three are one set.
export function findOverlaps<T extends Nestable>(chains: Chain<T>[]) {
  const paths = new Map(chains.map((c) => [c, listPaths(c)]));
  const sharedBy = (a: Chain<T>, b: Chain<T>) => [...paths.get(a)!].filter((f) => paths.get(b)!.has(f));
  const left = new Set(chains);
  const alone: Chain<T>[] = [];
  const sets: { chains: Chain<T>[]; overlap: Overlap }[] = [];
  for (const first of chains) {
    if (!left.delete(first)) continue;
    const members = new Set([first]);
    // Grows as chains join it, so those that share a file with a later member join too.
    for (const member of members) {
      for (const other of left) {
        if (!sharedBy(member, other).length) continue;
        left.delete(other);
        members.add(other);
      }
    }
    if (members.size === 1) {
      alone.push(first);
      continue;
    }
    const inSet = chains.filter((c) => members.has(c));
    const files = [...new Set(inSet.flatMap((a, i) => inSet.slice(i + 1).flatMap((b) => sharedBy(a, b))))].sort();
    sets.push({ chains: inSet, overlap: { text: describeOverlap(inSet, files), files } });
  }
  return { alone, sets };
}
