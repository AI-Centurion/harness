import { useEffect, useState } from "react";
import { invoke } from "../transport";
import { type QueueItem } from "../util";

// The item's brief, read again whenever the item changes; why it could not be read in its place.
export function useBrief(item: QueueItem) {
  const [brief, setBrief] = useState<string | null>(null);
  useEffect(() => {
    let live = true;
    invoke<string>("queue_brief", { id: item.id }).then((b) => live && setBrief(b), (e) => live && setBrief(`The ticket could not be read: ${String(e)}`));
    return () => void (live = false);
  }, [item.id, item.updated_at]);
  return brief;
}
