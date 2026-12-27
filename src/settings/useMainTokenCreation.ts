import { useEffect, useRef, useState } from "react";
import { Channel, invoke } from "../transport";

/** How creating the main login's token is going on the Mac (main_token_setup.rs `Progress`). It never holds the token. */
export type MainTokenProgress =
  | { state: "waiting"; signInLink: string | null; codeAsked: boolean }
  | { state: "saved" }
  | { state: "failed"; reason: string };

const STARTING: MainTokenProgress = { state: "waiting", signInLink: null, codeAsked: false };

// Runs `claude setup-token` hidden on the Mac while mounted, again for each new `attempt` object. The Mac reads and saves the
// token it prints and tells only how it goes. Unmounting or a new attempt ends the one running.
export function useMainTokenCreation(attempt: object) {
  const [progress, setProgress] = useState(STARTING);
  // Each attempt's own id, so ending one on the Mac cannot end the next.
  const run = useRef("");
  useEffect(() => {
    const id = crypto.randomUUID();
    run.current = id;
    setProgress(STARTING);
    let live = true;
    const onProgress = new Channel<MainTokenProgress>();
    onProgress.onmessage = (p) => live && setProgress(p);
    const started = invoke("create_main_claude_token", { run: id, onProgress }).catch((e) => live && setProgress({ state: "failed", reason: String(e) }));
    return () => {
      live = false;
      // Once the start has answered, so the cancel cannot reach the Mac first and leave it running.
      void started.then(() => invoke("cancel_main_claude_token", { run: id })).catch(() => {});
    };
  }, [attempt]);
  const sendCode = (code: string) => invoke("send_main_claude_token_code", { run: run.current, code });
  return { progress, sendCode };
}
