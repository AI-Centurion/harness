import { type Staged, stagedName, stagedStatus } from "./staged";

export function StagedList({ staged, adding, onRemove }: { staged: Staged[]; adding: boolean; onRemove: (index: number) => void }) {
  if (!staged.length) return <p className="muted staged-empty">Nothing on the list yet.</p>;
  return (
    <ul aria-label="To add" className="staged">
      {staged.map((s, i) => {
        const name = stagedName(s);
        const errorId = `staged-error-${i}`;
        return (
          <li key={`${s.kind}:${s.value}`} title={s.value}>
            <span className="staged-name">{name}</span>
            <span className="muted staged-status">{stagedStatus(s)}</span>
            <button type="button" className="remove" aria-label={`Remove ${name} from the list`} aria-describedby={s.error ? errorId : undefined} disabled={adding} onClick={() => onRemove(i)}>
              ×
            </button>
            {s.error && (
              <p id={errorId} className="error">
                {s.error}
              </p>
            )}
          </li>
        );
      })}
    </ul>
  );
}
