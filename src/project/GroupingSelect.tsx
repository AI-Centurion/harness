import { PR_GROUPINGS, type PrGrouping } from "./groupPrs";

export function GroupingSelect({ grouping, onChoose }: { grouping: PrGrouping; onChoose: (m: PrGrouping) => void }) {
  // The heading folds on a click; the label and the dropdown must not reach it.
  return (
    <label className="pr-grouping" onClick={(e) => e.stopPropagation()} onMouseDown={(e) => e.stopPropagation()}>
      Group:
      <select aria-label="Group pull requests by" value={grouping} onChange={(e) => onChoose(e.target.value as PrGrouping)}>
        {PR_GROUPINGS.map(([m, label]) => (
          <option key={m} value={m}>
            {label}
          </option>
        ))}
      </select>
    </label>
  );
}
