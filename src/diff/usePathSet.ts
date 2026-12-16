import { useState } from "react";

// A set of file paths, as state, holding `initial` at first.
export function usePathSet(initial: string[] = []) {
  const [paths, setPaths] = useState<ReadonlySet<string>>(() => new Set(initial));
  const add = (path: string) => setPaths((s) => new Set(s).add(path));
  const toggle = (path: string) =>
    setPaths((s) => {
      const next = new Set(s);
      if (!next.delete(path)) next.add(path);
      return next;
    });
  return { has: (path: string) => paths.has(path), add, toggle };
}
