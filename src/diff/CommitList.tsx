import { openLink, plural } from "../util";
import { PullIcon } from "../icons";
import { type Commit } from "./types";
import { useFollowedState } from "../follow/screenStates";

// "N commits ▾", opening in place a list of the pull request's commits, oldest first; a merge of the base branch reads
// "merged from <base>".
export function CommitList({ commits, onOpenPr }: { commits: Commit[]; onOpenPr: (number: number) => void }) {
  const [open, setOpen] = useFollowedState("commits", false);
  return (
    <span className="pr-commits">
      <button className="pr-commits-toggle" aria-expanded={open} onClick={() => setOpen((o) => !o)}>
        {plural(commits.length, "commit", "commits")} {open ? "▴" : "▾"}
      </button>
      {open && (
        <ol className="pr-commits-list">
          {commits.map((c) => (
            <li key={c.oid}>
              <span className="pr-commit-message">{c.fromBase ? <span className="muted">merged from {c.fromBase}</span> : c.message}</span>
              <time className="muted" dateTime={c.date}>
                {new Date(c.date).toLocaleString(undefined, { dateStyle: "medium", timeStyle: "short" })}
              </time>
              {c.pr && (
                <a className="pr-commit-pr" href={c.pr.url} onClick={(e) => (e.preventDefault(), e.metaKey ? openLink(e.currentTarget.href, true) : onOpenPr(c.pr!.number))}>
                  <PullIcon /> #{c.pr.number} {c.pr.title}
                </a>
              )}
            </li>
          ))}
        </ol>
      )}
    </span>
  );
}
