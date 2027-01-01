import { useCallback, useEffect, useRef, useState } from "react";
import { invoke } from "../transport";

// A command's answer, asked for again every `every` ms and on `reload`; null until the first one. `args` may change.
export function usePolled<T>(cmd: string, args: Record<string, unknown>, every: number) {
  const [answer, setAnswer] = useState<T | null>(null);
  const key = JSON.stringify(args);
  const current = useRef(key);
  current.current = key;
  const reload = useCallback(async () => {
    try {
      const next = await invoke<T>(cmd, JSON.parse(key));
      // The same answer keeps its identity, so nothing renders again; one for earlier arguments is dropped.
      if (current.current === key) setAnswer((old) => (JSON.stringify(old) === JSON.stringify(next) ? old : next));
    } catch {
      // The next poll asks again.
    }
  }, [cmd, key]);
  useEffect(() => {
    void reload();
    const timer = setInterval(reload, every);
    return () => clearInterval(timer);
  }, [reload, every]);
  return [answer, reload] as const;
}
