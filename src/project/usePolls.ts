import { useEffect, useState } from "react";
import { invoke, shown, UNREACHABLE } from "../transport";

// usePoll for several folders at once: each folder's last answer under its path, fetch starts summed,
// busy while any call is in flight. `argsOf` gives the command's arguments for lists keyed by something other than a
// folder; a changed `reload` fetches again at once.
export function usePolls<T>(cmd: string, cwds: string[], open: boolean, ms: number, { argsOf = (cwd: string): Record<string, unknown> => ({ cwd }), reload = 0 } = {}) {
  const [results, setResults] = useState<Record<string, T | string>>({});
  const [fetches, setFetches] = useState(0);
  const [inFlight, setInFlight] = useState(0);
  const key = cwds.join("\n");
  useEffect(() => {
    if (!open) return;
    let stopped = false;
    const timers: ReturnType<typeof setTimeout>[] = [];
    for (const cwd of key ? key.split("\n") : []) {
      const load = () => {
        setFetches((n) => n + 1);
        setInFlight((n) => n + 1);
        shown()
          .then(() => invoke<T>(cmd, argsOf(cwd)))
          .then(
            (r) => !stopped && setResults((m) => ({ ...m, [cwd]: r })),
            // The phone lost the Mac: keep the last answer, as the bar at the top says so.
            (e) => !stopped && e !== UNREACHABLE && setResults((m) => ({ ...m, [cwd]: String(e) })),
          )
          .then(() => {
            if (stopped) return;
            setInFlight((n) => n - 1);
            timers.push(setTimeout(load, ms));
          });
      };
      load();
    }
    return () => {
      stopped = true;
      timers.forEach(clearTimeout);
      setInFlight(0);
    };
  }, [cmd, key, open, ms, reload]);
  return [results, fetches, inFlight > 0] as const;
}
