import { useMemo, useState } from "react";
import { useRankedRepos } from "../dialogs/useRankedRepos";
import { OwnerCard, RepoRow } from "./OwnerCard";
import type { OwnerRepo } from "./types";
import type { Adding } from "./useAdding";
import { useGithubOwners } from "./useGithubOwners";

// The GitHub half of the new project page: a card for each shown account, a menu that shows another of the person's
// organisations, a search across the shown accounts' repositories, and a field for any repository.
export function GitHubColumn({ adding }: { adding: Adding }) {
  const { owners, error, shown, hidden, repos, show, reload } = useGithubOwners();
  const [query, setQuery] = useState("");
  const [typed, setTyped] = useState("");
  const listed = useMemo(() => shown.flatMap((login) => (Array.isArray(repos[login]) ? (repos[login] as OwnerRepo[]) : [])), [shown, repos]);
  const byName = useMemo(() => new Map(listed.map((r) => [r.nameWithOwner, r])), [listed]);
  const names = useMemo(() => [...byName.keys()], [byName]);
  const found = useRankedRepos(!!query.trim(), query.trim(), names).flatMap((name) => {
    const repo = byName.get(name);
    return repo ? [repo] : [];
  });
  function addTyped() {
    if (!typed.trim()) return;
    void adding.add({ kind: "repo", value: typed.trim() });
    setTyped("");
  }
  return (
    <section className="source-column" aria-labelledby="github-heading">
      <header>
        <h2 id="github-heading">GitHub</h2>
        {hidden.length > 0 && (
          <select aria-label="Show another organisation" value="" onChange={(e) => e.target.value && show(e.target.value)}>
            <option value="">+ Show another org</option>
            {hidden.map((login) => (
              <option key={login}>{login}</option>
            ))}
          </select>
        )}
      </header>
      <input type="search" className="source-search" aria-label="Search repositories" placeholder="Search repositories" value={query} onChange={(e) => setQuery(e.target.value)} />
      {error && <p className="error">{error}</p>}
      {!owners && !error && <p className="muted">Loading your GitHub accounts…</p>}
      {query.trim() ? (
        <SearchResults found={found} adding={adding} />
      ) : (
        shown.map((login) => <OwnerCard key={login} owner={owners!.find((o) => o.login === login)!} repos={repos[login]} adding={adding} onCreated={() => void reload(login)} />)
      )}
      <form className="add-by-name" onSubmit={(e) => (e.preventDefault(), addTyped())}>
        <input aria-label="Any repository" placeholder="owner/repo or link" value={typed} onChange={(e) => setTyped(e.target.value)} />
        <button type="submit" disabled={!typed.trim()}>
          Clone
        </button>
      </form>
    </section>
  );
}

function SearchResults({ found, adding }: { found: OwnerRepo[]; adding: Adding }) {
  if (!found.length) return <p className="muted">No repository of the accounts shown matches.</p>;
  return (
    <section className="source-card" aria-label="Matching repositories">
      <ul className="add-list">
        {found.map((r) => (
          <RepoRow key={r.nameWithOwner} repo={r} adding={adding} full />
        ))}
      </ul>
    </section>
  );
}
