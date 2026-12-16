import { useEffect, useState } from "react";
import { type PushState, pushState } from "./push";
import { installListeners, installPrompt } from "./installPrompt";

// Chrome's install prompt as it arrives, and whether this page can get notifications: both followed only until the
// welcome steps are done.
export function useWelcomeChecks(done: boolean) {
  const [push, setPush] = useState<PushState>("loading");
  const [prompt, setPrompt] = useState(installPrompt);
  useEffect(() => {
    if (done) return;
    const l = () => setPrompt(installPrompt);
    installListeners.add(l);
    pushState().then(setPush, () => setPush("off"));
    return () => void installListeners.delete(l);
  }, [done]);
  return { push, setPush, prompt, setPrompt };
}
