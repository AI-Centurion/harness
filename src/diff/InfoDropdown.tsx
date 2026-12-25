import { useRef } from "react";
import { Icon } from "../icons";
import { useDismiss } from "./useDismiss";
import { type FactContext, FACTS } from "./facts";
import { useFollowedState } from "../follow/screenStates";

const InfoIcon = () => (
  <Icon>
    <circle cx="6" cy="6" r="4.8" />
    <path d="M6 5.4v3M6 3.6h0" />
  </Icon>
);

// A pushpin: filled when pinned, an outline when not.
const PinIcon = () => (
  <Icon className="pin-icon">
    <path className="pin-head" d="M4.2 1.5h3.6l-.5 3.2 1.9 2.1H2.8l1.9-2.1z" />
    <path d="M6 6.8v3.7" />
  </Icon>
);

// An "i" button, opening every fact on its own line with a pin button; a pinned fact also shows on the page. Escape or a click
// outside closes it.
export function InfoDropdown({ facts, unpinned, onPin }: { facts: FactContext; unpinned: string[]; onPin: (id: string, pinned: boolean) => void }) {
  const [open, setOpen] = useFollowedState("pull-request-info", false);
  const box = useRef<HTMLSpanElement>(null);
  useDismiss(open, () => setOpen(false), box);
  return (
    <span ref={box} className="pr-info">
      <button className="open icon-button" aria-label="Info" title="Info" aria-expanded={open} onClick={() => setOpen((o) => !o)}>
        <InfoIcon />
      </button>
      {open && (
        <ul className="pr-info-list" aria-label="Pull request info">
          {FACTS.map((f) => {
            const pinned = !unpinned.includes(f.id);
            return (
              <li key={f.id}>
                <button className={pinned ? "pin pinned" : "pin"} aria-pressed={pinned} aria-label={`Pin ${f.label}`} title={pinned ? "Pinned: shown on the page" : "Not pinned: shown only here"} onClick={() => onPin(f.id, !pinned)}>
                  <PinIcon />
                </button>
                <div className="pr-info-fact">{f.show(facts) || <span className="muted">{f.label}: none</span>}</div>
              </li>
            );
          })}
        </ul>
      )}
    </span>
  );
}
