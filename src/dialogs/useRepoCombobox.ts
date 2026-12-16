import { useState, type KeyboardEvent } from "react";
import { isArrowKey, stepHighlight } from "./highlight";
import { shouldSuggest, useRankedRepos } from "./useRankedRepos";

// The repository field's list of suggestions: which show, which is highlighted, and the keys that move through them.
export function useRepoCombobox(repo: string, setRepo: (repo: string) => void, cloning: boolean, repos: string[]) {
  const [listOpen, setListOpen] = useState(false);
  const [active, setActive] = useState(-1);

  const typed = repo.trim().toLowerCase();
  // Nothing while cloning, nor once the list is closed.
  const matches = useRankedRepos(listOpen && !cloning && shouldSuggest(typed, repos), typed, repos);
  const highlighted = matches[active];

  function pick(r: string) {
    setRepo(r);
    setListOpen(false);
  }

  function onKeyDown(e: KeyboardEvent<HTMLInputElement>) {
    if (!matches.length) return;
    if (isArrowKey(e.key)) {
      e.preventDefault();
      // Up from the first suggestion goes back to the typed text.
      setActive((a) => stepHighlight(a, e.key, matches.length));
    } else if (e.key === "Enter" && highlighted) {
      e.preventDefault();
      pick(highlighted);
    } else if (e.key === "Escape") {
      e.preventDefault();
      setListOpen(false);
    }
  }

  function onChange(value: string) {
    setRepo(value);
    setListOpen(true);
    setActive(-1);
  }

  return { matches, active, highlighted, pick, onKeyDown, onChange, onBlur: () => setListOpen(false) };
}

export type RepoCombobox = ReturnType<typeof useRepoCombobox>;
