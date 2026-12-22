import { baseName, type Row } from "../util";
import { CopyAddressButton } from "./CopyAddressButton";
import { AgentLine } from "./AgentLine";
import { SessionDots } from "./SessionDots";

// A session row's name: its session's own, else its folder's.
const sessionRowName = (r: Row) => r.session?.name ?? (r.old ? baseName(r.old.path) : "Untitled session");

// Why a row with no session shows no state: one starting in tmux, or nothing running.
const noSessionLabel = (r: Row) => (r.tmux ? "Starting" : "Not running");

// The folder a row stands for, for its tooltip; undefined for none.
const rowPath = (row: Row) => row.old?.path || undefined;

// A session row's line: its name and state, its dots, and for a folder its address to copy.
export function SessionLine({
  row,
  selected,
  open,
  unread,
  onSelect,
}: {
  row: Row;
  selected: boolean;
  open: boolean;
  unread: Set<string>;
  onSelect: () => void;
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
    </div>
  );
}
