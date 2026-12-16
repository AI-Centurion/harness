import { Fragment } from "react";
import { type FactContext, FACTS } from "./facts";

// The facts pinned for the pull request's state, in the row of facts and the rows below it, as the page always showed them.
export function PinnedFacts({ facts, unpinned }: { facts: FactContext; unpinned: string[] }) {
  const shown = FACTS.filter((f) => !unpinned.includes(f.id)).map((f) => ({ ...f, node: f.show(facts) }));
  const inline = shown.filter((f) => !f.row && f.node);
  return (
    <div className="pr-meta">
      {inline.length > 0 && (
        <div className="pr-facts">
          {inline.map((f) => (
            <Fragment key={f.id}>{f.node}</Fragment>
          ))}
        </div>
      )}
      {shown.filter((f) => f.row).map((f) => <Fragment key={f.id}>{f.node}</Fragment>)}
    </div>
  );
}
