import { type Nestable, type Nested } from "./nestPrs";

// A top pull request and those nested under it.
export type Chain<T> = Nested<T>[];
// Marks the chains of one set that change the same files; each set has its own.
export type Overlap = symbol;

const listPaths = <T extends Nestable>(chain: Chain<T>) => new Set(chain.flatMap(({ pr: { files = [] } }) => files));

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
    .map((set) => ({ chains: set, overlap: Symbol("overlap") }));
  return { alone: connected.filter((set) => set.length === 1).flat(), sets };
}
