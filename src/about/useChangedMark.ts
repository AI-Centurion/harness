import { useCallback, useEffect, useState } from "react";

// How long the account in use is marked after Automatic changes to it.
export const CHANGED_MARK_MS = 2 * 60_000;

// Whether to mark the account in use as changed, and `note`, to call with its change time in seconds (or null) each
// time the rows load. The mark ends on a timer at two minutes after the change, not at the next load.
export function useChangedMark(): [boolean, (changedAt: number | null) => void] {
  // When the mark ends, in milliseconds; 0 when there is none.
  const [markEnd, setMarkEnd] = useState(0);
  const note = useCallback((changedAt: number | null) => {
    const end = changedAt === null ? 0 : changedAt * 1000 + CHANGED_MARK_MS;
    setMarkEnd(end > Date.now() ? end : 0);
  }, []);
  useEffect(() => {
    if (!markEnd) return;
    const timer = setTimeout(() => setMarkEnd(0), markEnd - Date.now());
    return () => clearTimeout(timer);
  }, [markEnd]);
  return [markEnd > 0, note];
}
