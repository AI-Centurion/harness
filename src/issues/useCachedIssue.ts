import { useEffect, useState } from "react";
import { invoke } from "../transport";

type Answer<T> = { issue: T | null; error: string | null };

// An issue at once from the copy command `saved` returns, then as command `fresh` fetches it, both called with `args`.
// `error` says why the fetch failed; the saved copy then stays. `refresh` fetches again.
export function useCachedIssue<T>(saved: string, fresh: string, args: Record<string, unknown>) {
  const [{ issue, error }, setAnswer] = useState<Answer<T>>({ issue: null, error: null });
  const [fetches, setFetches] = useState(0);
  const key = JSON.stringify(args);
  useEffect(() => {
    let stopped = false;
    let fetched = false;
    if (!fetches)
      invoke<T | null>(saved, args).then(
        // A late copy never replaces the fetched issue.
        (copy) => !stopped && !fetched && copy && setAnswer((a) => ({ ...a, issue: copy })),
        () => {},
      );
    invoke<T>(fresh, args).then(
      (i) => {
        fetched = true;
        if (!stopped) setAnswer({ issue: i, error: null });
      },
      (e) => !stopped && setAnswer((a) => ({ ...a, error: String(e) })),
    );
    return () => {
      stopped = true;
    };
  }, [saved, fresh, key, fetches]);
  return { issue, error, refresh: () => setFetches((n) => n + 1) };
}
