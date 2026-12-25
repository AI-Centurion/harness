import { useFollowedSet } from "../follow/screenStates";

// A set of file paths, as state, named `key` for followers, holding `initial` at first.
export function usePathSet(key: string, initial: string[] = []) {
  const [paths, setPaths] = useFollowedSet(key, initial);
  const add = (path: string) => setPaths((s) => new Set(s).add(path));
  const toggle = (path: string) =>
    setPaths((s) => {
      const next = new Set(s);
      if (!next.delete(path)) next.add(path);
      return next;
    });
  return { has: (path: string) => paths.has(path), add, toggle };
}
