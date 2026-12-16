import { type Row, unreadKey } from "../util";
import { AgentDot, Dot } from "../queue";

// A session row's dots: its session is blocked or asks something, and the user has not opened it.
export function SessionDots({ row, unread }: { row: Row; unread: Set<string> }) {
  return (
    <>
      <AgentDot asking={!!row.session?.asking} blocked={row.session?.blocked} />
      {unread.has(unreadKey.session(row.key)) && <Dot kind="unread" />}
    </>
  );
}
