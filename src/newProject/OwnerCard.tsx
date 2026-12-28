import { useState } from "react";
import { invoke } from "../transport";
import { plural } from "../util";
import { AddRow } from "./AddRow";
import { NewNameForm } from "./NewNameForm";
import type { GithubOwner, OwnerRepo } from "./types";
import type { Adding } from "./useAdding";
import { updatedAgo } from "./updatedAgo";

// How many of an account's repositories its card lists, the latest updated.
const LATEST = 5;

// One GitHub account: why it is shown, its latest updated repositories to add, and a form that creates a new one in it
// and adds that.
export function OwnerCard({ owner, repos, adding, onCreated }: { owner: GithubOwner; repos: OwnerRepo[] | { error: string } | undefined; adding: Adding; onCreated: () => void }) {
  const [creating, setCreating] = useState(false);
  const note = owner.personal ? "your own account" : "organisation";
  const count = owner.recent_pull_requests ? ` · ${plural(owner.recent_pull_requests, "pull request", "pull requests")} of yours this month` : "";
  async function create(name: string) {
    try {
      const repo = await invoke<string>("create_github_repo", { owner: owner.login, name });
      onCreated();
      void adding.add({ kind: "repo", value: repo });
      return null;
    } catch (e) {
      return String(e);
    }
  }
  return (
    <section className="source-card" aria-label={owner.login}>
      <header>
        <b>{owner.login}</b>
        <button type="button" className="link" onClick={() => setCreating(true)}>
          + New repository
        </button>
        <small>
          {note}
          {count}
        </small>
      </header>
      {creating && <NewNameForm label={`New repository in ${owner.login}`} placeholder="Name of the private repository" onCreate={create} onClose={() => setCreating(false)} />}
      {!repos ? (
        <p className="muted">Loading…</p>
      ) : "error" in repos ? (
        <p className="error">{repos.error}</p>
      ) : !repos.length ? (
        <p className="muted">No repositories yet.</p>
      ) : (
        <ul className="add-list">
          {repos.slice(0, LATEST).map((r) => (
            <RepoRow key={r.nameWithOwner} repo={r} adding={adding} />
          ))}
        </ul>
      )}
    </section>
  );
}

// A repository to add: its name, whether it is private, and when it was last updated.
export function RepoRow({ repo, adding, full }: { repo: OwnerRepo; adding: Adding; full?: boolean }) {
  const item = { kind: "repo" as const, value: repo.nameWithOwner };
  const detail = `${repo.isPrivate ? "private · " : ""}updated ${updatedAgo(repo.updatedAt, Date.now())}`;
  const name = full ? repo.nameWithOwner : repo.nameWithOwner.split("/")[1];
  return <AddRow name={name} label={repo.nameWithOwner} detail={detail} state={adding.stateOf(item)} cloning onAdd={() => void adding.add(item)} />;
}
