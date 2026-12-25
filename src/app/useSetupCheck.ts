import { useEffect, useState } from "react";
import { invoke, isRemote } from "../transport";
import { type SetupCheck } from "../util";

// First-start setup, Mac window only. `setup` is the last check while something Harness needs is missing, with `done`
// once all of it is found and the page's last step is over; null when nothing was missing at start. `setupLocked` is
// true until it is done, while the rest of the window is disabled.
export function useSetupCheck({ selectedId, setSettingsOpen }: { selectedId: string | null; setSettingsOpen: (open: boolean) => void }) {
  const [setup, setSetup] = useState<{ check: SetupCheck; done: boolean } | null>(null);
  const setupLocked = !!setup && !setup.done;
  // Settings put back by a reload close while setup holds the window, as Cmd+, does not open them then.
  useEffect(() => void (setupLocked && setSettingsOpen(false)), [setupLocked]);
  useEffect(() => {
    if (isRemote) return;
    let stopped = false;
    let shown = false;
    let timer: ReturnType<typeof setTimeout> | undefined;
    // Each check after the last answered, every 2 seconds, while the setup page is up.
    const load = () =>
      invoke<SetupCheck>("setup_check").then(
        (check) => {
          if (stopped) return;
          const allFound = check.items.every((i) => i.found);
          if (allFound && !shown) return; // all found at start: no setup page, as before setup existed
          shown = true;
          setSetup({ check, done: false });
          if (allFound) return; // the page's last step ends it (endSetup)
          timer = setTimeout(load, 2000);
        },
        () => !stopped && (timer = setTimeout(load, 2000)),
      );
    load();
    return () => {
      stopped = true;
      clearTimeout(timer);
    };
  }, []);
  const endSetup = () => {
    setSetup((s) => s && { ...s, done: true });
    invoke("end_setup").catch(() => {});
  };
  // The setup-finished message stays until a project is picked or created.
  useEffect(() => setSetup((s) => (s?.done ? null : s)), [selectedId]);
  return { setup, setupLocked, endSetup };
}
