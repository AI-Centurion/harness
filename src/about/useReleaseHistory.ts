import { useEffect, useState } from "react";
import { invoke } from "../transport";
import { type ReleaseNotes } from "./types";

export type ReleaseHistory = { seen: string | null; notes: ReleaseNotes[] };

// The release history, fetched from GitHub once on mount (see history in update.rs), or why it could not be.
export function useReleaseHistory() {
  const [history, setHistory] = useState<ReleaseHistory | null>(null);
  const [error, setError] = useState<string | null>(null);
  useEffect(() => {
    invoke<ReleaseHistory>("release_history").then(setHistory, (e) => setError(String(e)));
  }, []);
  return { history, error };
}
