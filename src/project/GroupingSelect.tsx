import { PR_GROUPINGS, type PrGrouping } from "./groupPrs";

const LABEL = "Group pull requests by";

export function GroupingSelect({ grouping, onChoose }: { grouping: PrGrouping; onChoose: (m: PrGrouping) => void }) {
  return (
    <select className="pr-grouping" aria-label={LABEL} title={LABEL} value={grouping} onChange={(e) => onChoose(e.target.value as PrGrouping)}>
      {PR_GROUPINGS.map(([m, label]) => (
        <option key={m} value={m}>
          {label}
        </option>
      ))}
    </select>
  );
}
