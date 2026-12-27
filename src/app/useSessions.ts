import { type Dispatch, type SetStateAction, useCallback, useEffect, useRef } from "react";
import { invoke } from "../transport";
import { noteCold, type Project, seedCollapsed, type Session, startFilling } from "../util";
import type { Open } from "./useQueueState";

export function useSessions({ setSessionsFetches, setSessions, setSessionsDone, setTmuxSessions, setProjects, setDialog, setLoadError, loadStarted, loadLanded }: {
  setSessionsFetches: Dispatch<SetStateAction<number>>;
  setSessions: Dispatch<SetStateAction<Session[]>>;
  setSessionsDone: Dispatch<SetStateAction<number>>;
  setTmuxSessions: Dispatch<SetStateAction<string[]>>;
  setProjects: Dispatch<SetStateAction<Project[]>>;
  setDialog: Dispatch<SetStateAction<Open["dialog"]>>;
  setLoadError: Dispatch<SetStateAction<string | null>>;
  // The project changes' loadStarted and loadLanded (useOptimisticCall), so a list loaded after a change replaces it.
  loadStarted: () => number;
  loadLanded: (load: number) => void;
}) {
  // Both fail only when the phone loses the Mac: the last lists stay, so the terminal on screen stays.
  const loadSessions = useCallback(
    () => {
      setSessionsFetches((n) => n + 1);
      return invoke<Session[]>("list_remote_sessions")
        .then((s) => {
          setSessions(s);
          noteCold(s);
        }, () => {})
        .finally(() => setSessionsDone((n) => n + 1));
    },
    [],
  );

  const loadTmux = useCallback(
    () => invoke<string[]>("tmux_sessions").then(setTmuxSessions, () => {}),
    [],
  );

  // Only the latest call's answer is shown, so a poll that answers after a change cannot put back the list from before it.
  // The poll's (quiet) keeps the last list and shows no error when the Mac cannot be reached.
  const loads = useRef(0);
  const load = useCallback((quiet = false) => {
    const n = ++loads.current;
    const started = loadStarted();
    return invoke<Project[]>("list_projects", { includeArchived: true }).then(
      (p) => {
        if (n !== loads.current) return;
        setProjects(p);
        loadLanded(started);
        // A dialog put back by a reload, for a project deleted or archived meanwhile, does not reopen.
        setDialog((d) => (d && p.some((x) => x.id === d.id && !x.archived) ? d : null));
        // A project's mark that its groups open as they fill is put on by the seeding, so filling starts after it.
        void seedCollapsed(p.map((x) => x.id)).then(() => startFilling(p));
        setLoadError(null);
      },
      (e) => void (n === loads.current && !quiet && setLoadError(String(e))),
    );
  }, []);

  useEffect(() => void load(), [load]);
  return { loadSessions, loadTmux, loads, load };
}
