import { useEffect, useRef } from "react";
import { invoke } from "./transport";
import { type Asked } from "./util";

export type AskState = { picks: number[][]; other: string[]; tab: number };

// Whether a saved state still fits the questions: one entry per question, every pick one of its question's choices.
function fits(s: unknown, questions: Asked["questions"]): s is AskState {
  const v = s as Partial<AskState> | null;
  return (
    !!v &&
    typeof v.tab === "number" &&
    Array.isArray(v.picks) &&
    Array.isArray(v.other) &&
    v.picks.length === questions.length &&
    v.other.length === questions.length &&
    v.tab >= 0 &&
    v.tab < questions.length &&
    v.other.every((t) => typeof t === "string") &&
    v.picks.every((p, i) => Array.isArray(p) && p.every((n) => Number.isInteger(n) && n >= 1 && n <= questions[i].options.length))
  );
}

// Saves a question card's picks, typed answers and open tab in the project's state under `key`, so a restart shows them
// again. `restore` gets the saved state if it fits the questions and the user has not picked or typed since the card
// opened. Without a project nothing is loaded or saved.
export function useSavedAsk(project: string | null | undefined, key: string, questions: Asked["questions"], restore: (s: AskState) => void) {
  const timer = useRef<number | undefined>(undefined);
  const touched = useRef(false);
  const restoreRef = useRef(restore);
  restoreRef.current = restore;
  useEffect(() => {
    if (!project) return;
    let live = true;
    invoke<Record<string, unknown>>("get_project_state", { id: project })
      .then((s) => {
        if (live && !touched.current && fits(s[key], questions)) restoreRef.current(s[key] as AskState);
      })
      .catch(() => {});
    return () => void (live = false);
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [project, key]);
  useEffect(() => () => window.clearTimeout(timer.current), []);
  const write = (value: AskState | null) => invoke("save_project_state", { id: project, state: { [key]: value } }).catch(() => {});
  // Typing saves once it pauses (`immediate` false); a click saves at once.
  const save = (state: AskState, immediate: boolean) => {
    touched.current = true;
    if (!project) return;
    window.clearTimeout(timer.current);
    if (immediate) void write(state);
    else timer.current = window.setTimeout(() => void write(state), 500);
  };
  const clear = () => {
    window.clearTimeout(timer.current);
    if (project) void write(null);
  };
  return { save, clear };
}
