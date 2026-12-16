import { useEffect, useState } from "react";
import { invoke } from "../transport";

const CLONE_URL = /^(https?:|git@|ssh:)/;

// Typed text gets suggestions unless it is blank, a clone URL, or a suggestion exactly.
export function shouldSuggest(typed: string, repos: string[]) {
  return !!typed && !CLONE_URL.test(typed) && !repos.some((r) => r.toLowerCase() === typed);
}

// The best eight of `repos` for the typed text, while `suggest` is on; none while it is off.
export function useRankedRepos(suggest: boolean, typed: string, repos: string[]) {
  const [ranked, setRanked] = useState<string[]>([]);

  useEffect(() => {
    if (!suggest) return;
    let current = true;
    invoke<string[]>("rank_repos", { query: typed, repos }).then(
      (r) => current && setRanked(r.slice(0, 8)),
      () => current && setRanked([]),
    );
    // A reply to earlier text is dropped.
    return () => {
      current = false;
    };
  }, [suggest, typed, repos]);

  return suggest ? ranked : [];
}
