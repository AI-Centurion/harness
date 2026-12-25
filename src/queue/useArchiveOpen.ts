import { useEffect, useState } from "react";
import { type ArchiveTarget } from "../util";
import { useFollowedValue } from "../follow/screenStates";
import { isFollowing } from "../follow/session";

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
    // What a presenter opens is not saved as this person's.
    if (!isFollowing())
      try {
        if (open) localStorage.setItem(key, "1");
        else localStorage.removeItem(key);
      } catch {}
    setState({ ...current, open });
  };
  useEffect(() => void (target && setArchive(true)), [target]);
  const open = useFollowedValue(`archive:${project}`, current.open);
  if (open && !current.mounted) setState({ ...current, mounted: true });
  return { archive: open, setArchive, archiveMounted: current.mounted || open };
}
