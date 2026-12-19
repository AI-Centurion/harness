import { PR_GROUPINGS, type PrGrouping } from "./groupPrs";

// `label` names what is grouped where the heading holds more than pull requests, as WORK does.
export function GroupingSelect({ grouping, onChoose, label = "Group:" }: { grouping: PrGrouping; onChoose: (m: PrGrouping) => void; label?: string }) {
  // The heading folds on a click; the label and the dropdown must not reach it.
  return (
    <label className="pr-grouping" onClick={(e) => e.stopPropagation()} onMouseDown={(e) => e.stopPropagation()}>
      {label}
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
