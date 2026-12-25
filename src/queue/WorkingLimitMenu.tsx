import { useRef } from "react";
import { type QueueCall } from "../util";
import { MenuIcon } from "../icons";
import { useCloseOnEscapeOrOutside } from "../about";
import { WorkingLimit } from "./WorkingLimit";
import { useFollowedState } from "../follow/screenStates";

// The limit folded into a hamburger button that opens a small menu holding the same select.
export function WorkingLimitMenu({ project, limit, call, busy }: { project: string; limit: [number, number]; call: QueueCall; busy: boolean }) {
  const [open, setOpen] = useFollowedState(`working-limit:${project}`, false);
  const box = useRef<HTMLDivElement>(null);
  useCloseOnEscapeOrOutside(open, box, setOpen);
  return (
    <div className="queue-limit-menu" ref={box}>
      <button className="queue-limit-button" aria-label="Work in Progress Limit" aria-expanded={open} title={`Work in Progress Limit: ${limit[0]}`} onClick={() => setOpen(!open)}>
        <MenuIcon />
      </button>
      {open && (
        <div className="queue-limit-popover">
          <WorkingLimit project={project} limit={limit} call={call} busy={busy} onChange={() => setOpen(false)} />
        </div>
      )}
    </div>
  );
}
