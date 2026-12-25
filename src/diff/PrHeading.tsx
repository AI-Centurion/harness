import { type PullRequestDiff } from "./types";

// `loading` shimmers the whole heading while the first fetch is still out.
export function PrHeading({ pr, reference, loading = false }: { pr: PullRequestDiff; reference: string; loading?: boolean }) {
  return (
    <h2 className={loading ? "pr-title-busy" : undefined} aria-busy={loading || undefined}>
      <span className="pr-reference">{reference}</span> {pr.title}
    </h2>
  );
}
