import { type Staged, stagedName, stagedStatus } from "./staged";

// The items to add, each with its own Show Dependabot pull requests box, its progress, and a button that takes it off.
export function StagedList({
  staged,
  adding,
  onRemove,
  onDependabot,
}: {
  staged: Staged[];
  adding: boolean;
  onRemove: (index: number) => void;
  onDependabot: (index: number, dependabot: boolean) => void;
}) {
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
            <label className="staged-dependabot" title={`Show Dependabot pull requests from ${name}`}>
              <input
                type="checkbox"
                aria-label={`Show Dependabot pull requests from ${name}`}
                checked={s.dependabot}
                disabled={adding}
                onChange={(e) => onDependabot(i, e.target.checked)}
              />{" "}
              Dependabot
            </label>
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
