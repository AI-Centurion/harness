export type Nestable = { cwd: string; headRefName: string; baseRefName?: string; state?: string; files?: string[] };
export type Nested<T> = { pr: T; depth: number };

// A branch in its own repository, as working trees and pull requests are matched by both.
export const formatBranchKey = (cwd: string, branch: string | null | undefined) => `${cwd}\n${branch}`;

// The pull requests on each branch, under the branch's key.
function indexByHead<T extends Nestable>(prs: T[]) {
  const byHead = new Map<string, T[]>();
  for (const p of prs) {
    const k = formatBranchKey(p.cwd, p.headRefName);
    byHead.set(k, [...(byHead.get(k) ?? []), p]);
  }
  return byHead;
}

// Each pull request's parent: the first other one in `prs` whose branch it goes into.
function findParents<T extends Nestable>(prs: T[]) {
  const byHead = indexByHead(prs);
  const parent = new Map<T, T>();
  for (const p of prs) {
    const q = byHead.get(formatBranchKey(p.cwd, p.baseRefName))?.find((q) => q !== p);
    if (q) parent.set(p, q);
  }
  return parent;
}

// Each parent's children, in `prs` order.
function listChildren<T>(prs: T[], parent: Map<T, T>) {
  const children = new Map<T, T[]>();
  for (const p of prs) {
    const q = parent.get(p);
    if (q) children.set(q, [...(children.get(q) ?? []), p]);
  }
  return children;
}

// `prs` in the same order, except that a pull request into another listed one's branch in the same folder comes right
// after it (after its earlier children), one level deeper, to any depth. Only those `nests` allows are moved or nested.
// A merged one is listed only under its parent.
export function nestPrs<T extends Nestable>(prs: T[], nests: (p: T) => boolean): Nested<T>[] {
  // Each pull request's parent and children worked out once: the panel nests on every render, and `nests` scans the list.
  const parent = findParents(prs.filter(nests));
  const children = listChildren(prs, parent);
  const out: Nested<T>[] = [];
  const seen = new Set<T>();
  const add = (p: T, depth: number) => {
    if (seen.has(p)) return;
    seen.add(p);
    out.push({ pr: p, depth });
    children.get(p)?.forEach((c) => add(c, depth + 1));
  };
  const roots = prs.filter((p) => p.state !== "MERGED");
  roots.filter((p) => !parent.has(p)).forEach((p) => add(p, 0));
  // Two pull requests into each other's branches have no root; they stay, unnested.
  roots.forEach((p) => add(p, 0));
  return out;
}
