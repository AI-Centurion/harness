import { type PullRequestDiff } from "./types";

export function PrHeading({ pr, reference }: { pr: PullRequestDiff; reference: string }) {
  return (
    <h2>
      {reference} {pr.title}
    </h2>
  );
}
