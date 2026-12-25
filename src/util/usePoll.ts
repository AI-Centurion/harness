import { useEffect, useState } from "react";
import { invoke, shown, UNREACHABLE } from "../transport";

// Calls `cmd` for `cwd` now, then again `ms` after each answer while `open`, so calls never overlap
// and answer in order. Holds null until the first answer, then the result or the error message;
// keeps the last answer while closed, so the panel slides shut and reopens with it.
// Also returns how many calls have started and whether one is in flight, for a heading.
export function usePoll<T>(cmd: string, cwd: string, open: boolean, ms: number, number?: number, path?: string, reload: unknown = 0, id?: string) {
  const [result, setResult] = useState<T | string | null>(null);
  const [fetches, setFetches] = useState(0);
  const [busy, setBusy] = useState(false);
  useEffect(() => {
    if (!open) return;
    let stopped = false;
    let timer: ReturnType<typeof setTimeout>;
    const load = () => {
      setFetches((n) => n + 1);
      setBusy(true);
      shown()
        .then(() => invoke<T>(cmd, { cwd, number, path, id }))
        // The phone lost the Mac: keep the last answer, as the bar at the top says so.
        .then((r) => !stopped && setResult(r), (e) => !stopped && e !== UNREACHABLE && setResult(String(e)))
        .then(() => {
          if (stopped) return;
          setBusy(false);
          timer = setTimeout(load, ms);
        });
    };
    load();
    return () => {
      stopped = true;
      clearTimeout(timer);
      setBusy(false);
    };
  }, [cmd, cwd, open, ms, number, path, reload, id]);
  return [result, fetches, busy] as const;
}
