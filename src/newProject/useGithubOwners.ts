import { useEffect, useMemo, useState } from "react";
import { invoke } from "../transport";
import type { GithubOwner, OwnerRepo } from "./types";

// The accounts the page shows without being asked: the ones the person works in most.
const SHOWN_AT_FIRST = 2;
// The other accounts the person chose to show, kept for the next new project.
const CHOSEN_KEY = "newProjectOwners";

const chosenOwners = (): string[] => {
  try {
    // No saved choice parses as null, which is no list.
    const saved: unknown = JSON.parse(String(localStorage.getItem(CHOSEN_KEY)));
    return Array.isArray(saved) ? saved.filter((s) => typeof s === "string") : [];
  } catch {
    return [];
  }
};

// Each shown account's repositories, the latest updated first, or why they could not be listed.
export type OwnerRepos = Record<string, OwnerRepo[] | { error: string }>;

// The person's GitHub accounts, most used first; the ones shown, which are the first SHOWN_AT_FIRST and those chosen
// from the rest; and each shown account's repositories. `reload` lists an account's repositories again, after
// one was created in it.
export function useGithubOwners() {
  const [owners, setOwners] = useState<GithubOwner[] | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [chosen, setChosen] = useState(chosenOwners);
  const [repos, setRepos] = useState<OwnerRepos>({});
  useEffect(() => void invoke<GithubOwner[]>("github_owners").then(setOwners, (e) => setError(String(e))), []);
  const logins = useMemo(() => (owners ? owners.map((o) => o.login) : []), [owners]);
  // Kept the same between renders, as the search lists again whenever it changes.
  const shown = useMemo(
    () => (owners ? [...logins.slice(0, SHOWN_AT_FIRST), ...chosen.filter((c) => logins.indexOf(c) >= SHOWN_AT_FIRST)] : []),
    [owners, logins, chosen],
  );
  const reload = (login: string) =>
    invoke<OwnerRepo[]>("owner_repos", { owner: login }).then(
      (list) => setRepos((r) => ({ ...r, [login]: list })),
      (e) => setRepos((r) => ({ ...r, [login]: { error: String(e) } })),
    );
  // As text, so the effect runs when the accounts without a list change, not on every render.
  const missing = shown.filter((login) => !(login in repos)).join("\n");
  useEffect(() => {
    if (missing) missing.split("\n").forEach((login) => void reload(login));
  }, [missing]);
  function show(login: string) {
    const next = [...chosen.filter((c) => c !== login), login];
    localStorage.setItem(CHOSEN_KEY, JSON.stringify(next));
    setChosen(next);
  }
  return { owners, error, shown, hidden: logins.filter((l) => !shown.includes(l)), repos, show, reload };
}
