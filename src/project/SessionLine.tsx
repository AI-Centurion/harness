import { type ReactNode } from "react";
import { baseName, type Row } from "../util";
import { CopyAddressButton } from "./CopyAddressButton";
import { AgentLine } from "./AgentLine";
import { SessionDots } from "./SessionDots";

// A session row's name: its session's own, else its folder's, else its cloud session's.
function sessionRowName(r: Row) {
  const own = r.session?.name;
  if (r.old) return own ?? baseName(r.old.path);
  return own ?? (r.cloud ? (r.cloud.path ? `${baseName(r.cloud.path)} (cloud)` : "Cloud session") : "Untitled session");
}

// Why a row with no session shows no state: a cloud session, one starting in tmux, or nothing running.
const noSessionLabel = (r: Row) => (r.cloud ? "Cloud session" : r.tmux ? "Starting" : "Not running");

// The folder or cloud session path a row stands for, for its tooltip; undefined for neither.
const rowPath = (row: Row) => (row.old ?? row.cloud)?.path || undefined;

// A session row's line: its name and state, its dots, and for a folder its address to copy.
export function SessionLine({
  row,
  selected,
  open,
  unread,
  onSelect,
  remove,
}: {
  row: Row;
  selected: boolean;
  open: boolean;
  unread: Set<string>;
  onSelect: () => void;
  // A button after the line, such as the WORK mockup's trash.
  remove?: ReactNode;
}) {
  const session = row.session;
  return (
    <div className="row-line" title={rowPath(row)}>
      <AgentLine
        name={sessionRowName(row)}
        working={!!session?.working}
        fable={!!session?.fable}
        mark={session ? undefined : <span className="ring" role="img" aria-label={noSessionLabel(row)} />}
        dot={<SessionDots row={row} unread={unread} />}
        selected={selected}
        expanded={session ? open : undefined}
        onSelect={onSelect}
      />
      {row.old && <CopyAddressButton path={row.old.path} />}
      {remove}
    </div>
  );
}
