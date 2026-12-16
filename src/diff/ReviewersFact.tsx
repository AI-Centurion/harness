import { type PullRequestDiff } from "./types";
import { who } from "./who";

export function ReviewersFact({ reviewers }: { reviewers: NonNullable<PullRequestDiff["reviewers"]> }) {
  if (reviewers.length === 0) return <span className="muted">No reviewers</span>;
  return (
    <span>
      <span className="muted">Reviewers</span>
      {reviewers.filter(who).map((r) => (
        <span key={who(r)} className="pr-reviewer">
          {who(r)} <span className="muted">{r.state ? r.state.toLowerCase().replace("_", " ") : "asked"}</span>
        </span>
      ))}
    </span>
  );
}
