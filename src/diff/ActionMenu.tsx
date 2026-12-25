import { type ReactNode, type RefObject, useRef } from "react";
import { useFollowedState } from "../follow/screenStates";
import { useDismiss } from "./useDismiss";

type Props = {
  label: string;
  // Names the menu for the people following this screen.
  stateKey: string;
  button?: RefObject<HTMLButtonElement | null>;
  // Draws the items; `close` shuts the menu.
  children: (close: () => void) => ReactNode;
};

// A button that opens a menu of actions, which Escape or a click outside also shuts.
export function ActionMenu({ label, stateKey, button, children }: Props) {
  const [open, setOpen] = useFollowedState(stateKey, false);
  const box = useRef<HTMLSpanElement>(null);
  const close = () => setOpen(false);
  useDismiss(open, close, box);
  return (
    <span ref={box} className="pr-info">
      <button ref={button} className="open" aria-expanded={open} aria-haspopup="menu" onClick={() => setOpen((o) => !o)}>
        {label} ▾
      </button>
      {open && (
        <ul className="pr-info-list action-menu" role="menu" aria-label={label}>
          {children(close)}
        </ul>
      )}
    </span>
  );
}
