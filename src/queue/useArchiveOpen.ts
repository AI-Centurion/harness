import { useEffect, useState } from "react";
import { type ArchiveTarget } from "../util";

// Whether the project's Archive section is open (kept in localStorage per project, so switching projects shows each one's
// own state), opened by a link to an archived item, and whether it was ever opened for this project: it stays mounted once
// opened, so closing and reopening it animates without fetching it again.
export function useArchiveOpen(project: string, target: ArchiveTarget | null) {
  const key = `queueArchive:${project}`;
  const read = () => ({ project, open: localStorage.getItem(key) === "1", mounted: false });
  const [state, setState] = useState(read);
  const current = state.project === project ? state : read();
  if (current !== state) setState(current);
  const setArchive = (next: boolean | ((open: boolean) => boolean)) => {
    const open = typeof next === "function" ? next(current.open) : next;
    try {
      if (open) localStorage.setItem(key, "1");
      else localStorage.removeItem(key);
    } catch {}
    setState({ ...current, open });
  };
  useEffect(() => void (target && setArchive(true)), [target]);
  if (current.open && !current.mounted) setState({ ...current, mounted: true });
  return { archive: current.open, setArchive, archiveMounted: current.mounted || current.open };
}
