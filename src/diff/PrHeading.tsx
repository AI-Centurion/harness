import { type PullRequestDiff } from "./types";

// `loading` puts a spinner before the title while the first fetch is still out.
export function PrHeading({ pr, reference, loading = false }: { pr: PullRequestDiff; reference: string; loading?: boolean }) {
  return (
    <h2>
      {loading && <span className="spinner" role="status" aria-label="Loading pull request" />}
      {reference} {pr.title}
    </h2>
  );
}
