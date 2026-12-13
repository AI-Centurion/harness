import { useMemo, useRef, useState } from "react";
import { invoke } from "../transport";

// The change a command should make to the loaded data. `doneAt` is the number of the last load started when the command
// succeeded, null while it runs: a load started after that shows the change itself.
type Overlay<T> = { expect: (data: T) => T; doneAt: number | null };

// A command to run: `key` names what it works on, such as an item id or `project:<id>`, and stays busy while it runs;
// `expect` is the change it should make, shown at once; `onError`, when given, gets its error in place of the hook's.
export type OptimisticRun<T> = { cmd: string; args: Record<string, unknown>; key: string; expect?: (data: T) => T; onError?: (message: string) => void };

// Runs commands whose result shows at once. `shown` is `loaded` with the changes the commands should make applied; a
// load that starts after a command succeeded replaces its change, and a command that fails drops it and calls `onError`
// with the message. `busy` maps each key to the command running on it; a second command on a busy key does nothing.
// Every command ends with `reload`. A load calls `loadStarted` as it starts and `loadLanded` with its number as its
// data is set.
export function useOptimisticCall<T>(loaded: T, { onSuccess, onError, reload }: { onSuccess: () => void; onError: (message: string) => void; reload: () => void }) {
  const [overlays, setOverlays] = useState<Overlay<T>[]>([]);
  const [busy, setBusy] = useState<ReadonlyMap<string, string>>(new Map());
  // Read and written at once, so a double click sees the first click's key before React renders.
  const busyNow = useRef(new Map<string, string>());
  const loads = useRef(0);
  const shown = useMemo(() => overlays.reduce((data, o) => o.expect(data), loaded), [loaded, overlays]);

  const setBusyKey = (key: string, cmd: string | null) => {
    if (cmd === null) busyNow.current.delete(key);
    else busyNow.current.set(key, cmd);
    setBusy(new Map(busyNow.current));
  };

  const run = async ({ cmd, args, key, expect = (data) => data, onError: failed = onError }: OptimisticRun<T>) => {
    if (busyNow.current.has(key)) return false;
    setBusyKey(key, cmd);
    const overlay: Overlay<T> = { expect, doneAt: null };
    setOverlays((os) => [...os, overlay]);
    try {
      await invoke(cmd, args);
      const done = { ...overlay, doneAt: loads.current };
      setOverlays((os) => os.map((o) => (o === overlay ? done : o)));
      onSuccess();
      return true;
    } catch (e) {
      setOverlays((os) => os.filter((o) => o !== overlay));
      failed(String(e));
      return false;
    } finally {
      setBusyKey(key, null);
      reload();
    }
  };

  const loadStarted = () => ++loads.current;
  const loadLanded = (load: number) => setOverlays((os) => os.filter((o) => o.doneAt === null || o.doneAt >= load));

  return { shown, busy, run, loadStarted, loadLanded };
}
