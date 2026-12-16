import { useState } from "react";
import { invoke } from "../transport";
import { detectMacGone } from "./detectMacGone";

// Restarting Harness, and why the last try failed.
export function useRestart() {
  const [restarting, setRestarting] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const restart = () => {
    setRestarting(true);
    setError(null);
    invoke("restart_app").catch(async (e) => {
      if (await detectMacGone("restart button")) return;
      setRestarting(false);
      setError(String(e));
    });
  };
  return { restarting, error, restart };
}
