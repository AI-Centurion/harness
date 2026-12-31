import { baseName } from "../util";
import { type Nestable, type Nested } from "./nestPrs";

// A top pull request and those nested under it.
export type Chain<T> = Nested<T>[];
// Chains joined by files they change: `text` is the line over them, `files` every path two or more of them change.
export type Overlap = { text: string; files: string[] };

const listPaths = <T extends Nestable>(chain: Chain<T>) => new Set(chain.flatMap(({ pr: { files = [] } }) => files));

// The line over a set, such as "Both change vercel.json".
function describeOverlap<T extends Nestable>(chains: Chain<T>[], files: string[]) {
  const names = `${baseName(files[0])}${files.length > 1 ? ` and ${files.length - 1} more file${files.length > 2 ? "s" : ""}` : ""}`;
  const open = chains.flat().filter((r) => r.pr.state !== "MERGED");
  if (!open.every((r) => files.every((f) => r.pr.files?.includes(f)))) return `Overlap in ${names}`;
  return `${open.length === 2 ? "Both" : `All ${open.length}`} change ${names}`;
}

// The files both chains change.
type FindShared<T> = (a: Chain<T>, b: Chain<T>) => string[];

// `chains` split into connected sets: with A and B sharing a file, and B and C another, all three are one set. Sets and
// their chains keep the order of `chains`.
function splitConnected<T>(chains: Chain<T>[], findShared: FindShared<T>) {
  const left = new Set(chains);
  return chains.flatMap((first) => {
    if (!left.delete(first)) return [];
    const members = new Set([first]);
    // Grows as chains join it, so those that share a file with a later member join too.
    for (const member of members) {
      for (const other of left) {
        if (findShared(member, other).length && left.delete(other)) members.add(other);
      }
    }
    return [chains.filter((c) => members.has(c))];
  });
}

// The chains of one repository split into those that change no file another one changes, and the sets of those that do.
export function findOverlaps<T extends Nestable>(chains: Chain<T>[]) {
  const paths = new Map(chains.map((c) => [c, listPaths(c)]));
  const findShared: FindShared<T> = (a, b) => [...paths.get(a)!].filter((f) => paths.get(b)!.has(f));
  const connected = splitConnected(chains, findShared);
  const sets = connected
    .filter((set) => set.length > 1)
    .map((set) => {
      const files = [...new Set(set.flatMap((a, i) => set.slice(i + 1).flatMap((b) => findShared(a, b))))].sort();
      return { chains: set, overlap: { text: describeOverlap(set, files), files } };
    });
  return { alone: connected.filter((set) => set.length === 1).flat(), sets };
}
