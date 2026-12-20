import { type Invite, day } from "../sharing";

// One invited person as a badge with just their name; the × takes the invite back.
export function InvitedBadge({ invite, busy, onRemove }: { invite: Invite; busy: boolean; onRemove: () => void }) {
  return (
    <li className="invite-badge" title={`invited ${day(invite.added_at)}`}>
      <span>{invite.name}</span>
      <button type="button" disabled={busy} aria-label={`Remove ${invite.name}`} onClick={onRemove}>
        ×
      </button>
    </li>
  );
}
