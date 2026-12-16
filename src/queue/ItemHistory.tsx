import { useEffect, useState } from "react";
import { invoke } from "../transport";
import { type QueueItem } from "../util";

type HistoryEntry = { at: string; kind: "note" | "renamed"; text: string };

// The item's notes and renames, closed until opened; nothing when it has none.
export function ItemHistory({ item }: { item: QueueItem }) {
  const [entries, setEntries] = useState<HistoryEntry[]>([]);
  useEffect(() => {
    let live = true;
    invoke<HistoryEntry[]>("queue_history", { id: item.id }).then((h) => live && setEntries(h), () => live && setEntries([]));
    return () => void (live = false);
  }, [item.id, item.updated_at]);
  if (!entries.length) return null;
  return (
    <details className="brief-history">
      <summary>History ({entries.length})</summary>
      <ol>
        {entries.map((e, n) => (
          <li key={n}>
            <time dateTime={e.at}>{new Date(e.at).toLocaleString([], { dateStyle: "medium", timeStyle: "short" })}</time>
            <p className="brief-text">{e.kind === "renamed" ? `Renamed. It was titled: ${e.text}` : e.text}</p>
          </li>
        ))}
      </ol>
    </details>
  );
}
