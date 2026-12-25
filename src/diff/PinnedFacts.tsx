import { Fragment } from "react";
import { FACTS, type FactContext, type FactPlace } from "./facts";
import { type PrStatus } from "./describePrStatus";
import { PrStatusLabel } from "./PrStatusLabel";

// The pull request's status and its pinned facts: a line of short ones, the checks, then the agents and the commits.
export function PinnedFacts({ facts, unpinned, status }: { facts: FactContext; unpinned: string[]; status: PrStatus }) {
  const pinnedIn = (place: FactPlace) => FACTS.filter((f) => f.place === place && !unpinned.includes(f.id)).map((f) => <Fragment key={f.id}>{f.show(facts)}</Fragment>);
  return (
    <div className="pr-meta">
      <div className="muted pr-facts">
        <PrStatusLabel status={status} announced={facts.closed} />
        {pinnedIn("line")}
      </div>
      {pinnedIn("panel")}
      <div className="pr-activity">{pinnedIn("activity")}</div>
    </div>
  );
}
