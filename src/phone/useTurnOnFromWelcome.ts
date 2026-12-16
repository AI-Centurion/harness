import { useState } from "react";
import { type PushState, pushState, turnOnPush } from "./push";

// Turn on notifications in the welcome steps: on success they close; otherwise the step shows the state or error.
export function useTurnOnFromWelcome(setPush: (push: PushState) => void, close: () => void) {
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const run = async () => {
    setBusy(true);
    setError(null);
    try {
      await turnOnPush();
      const state = await pushState();
      if (state === "on") return close();
      setPush(state);
    } catch (e) {
      setError(String(e));
    }
    setBusy(false);
  };
  return { busy, error, run };
}
