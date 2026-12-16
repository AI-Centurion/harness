import { useEffect, useRef, useState } from "react";
import { invoke } from "../transport";

// `box`: the message field, given the focus back once images are added, so the user goes on typing.
// Text typed in a box, saved in the project's state under `draft:<key>` until sent, so a restart or another device
// opening the project shows it. Without a project (the assistant) it is kept only while the box is open.
export function useDraft(project: string | null, key: string): [string, (text: string) => void] {
  const [draft, setDraft] = useState({ key, text: "" });
  const timer = useRef<number | undefined>(undefined);
  useEffect(() => {
    if (!project) return;
    let live = true;
    invoke<Record<string, unknown>>("get_project_state", { id: project })
      .then((s) => {
        const t = s[`draft:${key}`];
        // Text typed before the saved draft arrived is kept.
        if (live && typeof t === "string") setDraft((d) => (d.key === key && d.text ? d : { key, text: t }));
      })
      .catch(() => {});
    return () => void (live = false);
  }, [project, key]);
  // A component that stays mounted while its key changes shows the new key's draft once it loads.
  const text = draft.key === key ? draft.text : "";
  const setText = (t: string) => {
    setDraft({ key, text: t });
    if (!project) return;
    window.clearTimeout(timer.current);
    const save = () => invoke("save_project_state", { id: project, state: { [`draft:${key}`]: t || null } }).catch(() => {});
    // Typing saves once it pauses; clearing the box after a send saves at once.
    if (t) timer.current = window.setTimeout(save, 500);
    else save();
  };
  return [text, setText];
}
