import { useEffect, useState } from "react";
import { invoke } from "../transport";

// Unpinned fact ids, one list for open pull requests and one for merged and closed ones (src-tauri/src/commands/settings.rs).
type PrPins = { open_unpinned: string[]; closed_unpinned: string[] };

// The pins as saved; until they load, and if they cannot, every fact is pinned. A pin click shows at once and saves on its own.
export function usePrPins() {
  const [pins, setPins] = useState<PrPins>({ open_unpinned: [], closed_unpinned: [] });
  const [error, setError] = useState<string | null>(null);
  useEffect(() => {
    invoke<PrPins | undefined>("get_pr_pins").then((p) => p && setPins(p), () => {});
  }, []);
  const unpinned = (closed: boolean) => (closed ? pins.closed_unpinned : pins.open_unpinned);
  const set = (closed: boolean, id: string, pinned: boolean) => {
    const key = closed ? "closed_unpinned" : "open_unpinned";
    setPins((p) => ({ ...p, [key]: pinned ? p[key].filter((u) => u !== id) : [...p[key].filter((u) => u !== id), id] }));
    setError(null);
    invoke<PrPins | undefined>("set_pr_pins", { closed, id, pinned }).then(
      (p) => p && setPins(p),
      (e) => setError(`Could not save the pin: ${e}`),
    );
  };
  return { unpinned, set, error };
}
