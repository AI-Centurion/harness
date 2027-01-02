import { useEffect, useState } from "react";
import { invoke } from "../transport";
import type { DriveItem } from "./types";

// How long the user stops typing before Google is asked.
const TYPING_PAUSE = 300;

// The Drive files and folders `query` finds, by name or as a pasted link, or those opened last without one: `items` is
// null until they are in.
export function useDriveItems(query: string) {
  const [found, setFound] = useState<{ query: string; items: DriveItem[] } | null>(null);
  const [error, setError] = useState<string | null>(null);
  useEffect(() => {
    let current = true;
    const ask = () => {
      const answer = query ? invoke<DriveItem[]>("find_drive_items", { query }) : invoke<DriveItem[]>("recent_drive_items");
      answer.then(
        (items) => current && (setFound({ query, items }), setError(null)),
        (e) => current && (setFound({ query, items: [] }), setError(String(e))),
      );
    };
    const timer = setTimeout(ask, query ? TYPING_PAUSE : 0);
    return () => {
      current = false;
      clearTimeout(timer);
    };
  }, [query]);
  return { items: found?.query === query ? found.items : null, error };
}
