import { type ReactNode, useEffect, useRef } from "react";
import { useDismiss } from "../diff/useDismiss";
import { useFollowedState } from "../follow/screenStates";

// A button above the transcript that drops down a list of an agent's commands, such as its runs on GitHub. The list
// stays open, for those following, under `followKey`; Escape or a press outside closes it.
export function RunsDropdown({ followKey, label, panelLabel, button, children }: {
  followKey: string;
  // The button's name, such as "1 running on GitHub".
  label: string;
  // The dropped-down list's name, such as "Runs on GitHub".
  panelLabel: string;
  button: ReactNode;
  children: ReactNode;
}) {
  const [open, setOpen] = useFollowedState(followKey, false);
  const box = useRef<HTMLDivElement>(null);
  const trigger = useRef<HTMLButtonElement>(null);
  const panel = useRef<HTMLDivElement>(null);
  useDismiss(open, () => setOpen(false), box);
  // The panel takes the focus, so Escape closes it and does not reach the log, where it stops the agent.
  useEffect(() => {
    if (open) panel.current?.focus();
  }, [open]);
  return (
    <div
      ref={box}
      className="runs-dropdown"
      onKeyDown={(e) => {
        if (e.key !== "Escape" || !open) return;
        e.preventDefault();
        trigger.current?.focus();
      }}
    >
      <button ref={trigger} className="runs-dropdown-button" aria-label={label} aria-haspopup="dialog" aria-expanded={open} onClick={() => setOpen((o) => !o)}>
        {button}
      </button>
      {open && (
        <div ref={panel} className="runs-dropdown-panel" role="dialog" aria-label={panelLabel} tabIndex={-1}>
          <ul>{children}</ul>
        </div>
      )}
    </div>
  );
}
