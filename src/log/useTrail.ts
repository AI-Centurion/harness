import { useEffect, useState } from "react";
import { invoke } from "../transport";

// A log's "Trail" switch, on until turned off, saved in the project's state under `trail:<key>` as useDraft saves
// text. Without a project (the assistant) it is kept in localStorage under the same key.
export function useTrail(project: string | null, key: string): [boolean, (on: boolean) => void] {
  const k = `trail:${key}`;
  const [state, setState] = useState(() => ({ k, on: !!project || localStorage.getItem(k) !== "false" }));
  useEffect(() => {
    if (!project) return setState({ k, on: localStorage.getItem(k) !== "false" });
    let live = true;
    invoke<Record<string, unknown>>("get_project_state", { id: project })
      .then((s) => live && setState({ k, on: s[k] !== false }))
      .catch(() => {});
    return () => void (live = false);
  }, [project, k]);
  const set = (on: boolean) => {
    setState({ k, on });
    if (project) invoke("save_project_state", { id: project, state: { [k]: on ? null : false } }).catch(() => {});
    else if (on) localStorage.removeItem(k);
    else localStorage.setItem(k, "false");
  };
  return [state.k === k && state.on, set];
}
