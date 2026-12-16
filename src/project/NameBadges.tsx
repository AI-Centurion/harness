import { Dot } from "../queue";
import { queueLabel, unreadLabel, waitingLabel } from "./labels";

// The counts and marks after a project's name: things waiting, things unread, queued items, production quality,
// and the account tag.
export function NameBadges({
  waiting,
  unreadCount,
  queue,
  productionQuality,
  accountTag,
}: {
  waiting: { questions: number; prs: number; blocked: boolean };
  unreadCount: number;
  queue: number;
  productionQuality: boolean;
  accountTag: [string, string] | null;
}) {
  return (
    <>
      {waiting.questions + waiting.prs > 0 ? (
        <span className={waiting.blocked ? "waiting blocked" : "waiting"} role="img" aria-label={waitingLabel(waiting)} title={waitingLabel(waiting)}>
          {waiting.questions + waiting.prs}
        </span>
      ) : waiting.blocked ? (
        // Nothing to count, but an agent has stopped on an error: the pulse alone.
        <Dot kind="blocked" label="An agent has stopped until you act" />
      ) : null}
      {unreadCount > 0 && (
        <span className="waiting unread" role="img" aria-label={unreadLabel(unreadCount)} title={unreadLabel(unreadCount)}>
          {unreadCount > 9 ? "9+" : unreadCount}
        </span>
      )}
      {queue > 0 && (
        <span className="queue-count" role="img" aria-label={queueLabel(queue)} title={queueLabel(queue)}>
          {queue}
        </span>
      )}
      {productionQuality && (
        <span className="fable" role="img" aria-label="Production quality">
          💪
        </span>
      )}
      {accountTag && (
        <span className="account-tag" title={accountTag[1]}>
          {accountTag[0]}
        </span>
      )}
    </>
  );
}
