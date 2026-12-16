import { type Person, lastSeen } from "../sharing";

// One invited group as a badge with just its name; the × takes the invite back.
export function InvitedBadge({ person, busy, onRemove }: { person: Person; busy: boolean; onRemove: () => void }) {
  const detail = [person.login, lastSeen(person)].filter(Boolean).join(" · ");
  return (
    <li className="invite-badge" title={detail}>
      <span>{person.name}</span>
      <button type="button" disabled={busy} aria-label={`Remove ${person.name}`} onClick={onRemove}>
        ×
      </button>
    </li>
  );
}
