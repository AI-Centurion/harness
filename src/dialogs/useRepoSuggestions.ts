import { useEffect, useState } from "react";
import { invoke } from "../transport";

// Kept for the app run, so the dialog suggests at once when opened again; refreshed on each open.
let repoCache: string[] = [];

// The repositories `gh` can see, and a note when it could not list them.
export function useRepoSuggestions() {
  const [repos, setRepos] = useState(repoCache);
  const [note, setNote] = useState<string | null>(null);
  // Silent behind a cached list, because suggestions already show.
  const [loading, setLoading] = useState(() => repoCache.length === 0);

  useEffect(() => {
    invoke<string[]>("repo_suggestions").then(
      (r) => setRepos((repoCache = r)),
      (e) => setNote(`No suggestions: ${e}`),
    ).finally(() => setLoading(false));
  }, []);

  return { repos, note, loading };
}
