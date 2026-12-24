import { type CSSProperties, type ReactNode, useEffect, useId, useRef, useState } from "react";
import { openLink } from "./about/links";
import { SettingsIcon } from "./settings/window/SettingsIcon";

const WIDTH = 300;
const GAP = 6;

// Under the button, or over it in the lower half of the window, and never past the window's sides.
function placeBy(button: HTMLElement): CSSProperties {
  const at = button.getBoundingClientRect();
  const left = Math.max(GAP, Math.min(at.left, innerWidth - WIDTH - GAP));
  return at.bottom < innerHeight / 2 ? { left, top: at.bottom + GAP } : { left, bottom: innerHeight - at.top + GAP };
}

// An info icon that opens a bubble with a control's help and links to read more. A click elsewhere, Escape or a scroll of
// what is behind it closes it. `about` names what it explains; `id` goes on the text, for the control's aria-describedby.
// `action` is a button under the text, for something about the control that is rarely needed; it closes the bubble.
export function HelpTip(props: {
  about: string;
  id?: string;
  links?: { label: string; url: string }[];
  action?: { label: string; run: () => void };
  children: ReactNode;
}) {
  const { about, id, links = [], action, children } = props;
  const bubbleId = useId();
  const button = useRef<HTMLButtonElement>(null);
  const bubble = useRef<HTMLDivElement>(null);
  const [open, setOpen] = useState(false);
  const [place, setPlace] = useState<CSSProperties>({});
  useEffect(() => {
    if (!open) return;
    const close = (e: Event) => !bubble.current?.contains(e.target as Node) && bubble.current?.hidePopover();
    document.addEventListener("scroll", close, true);
    return () => document.removeEventListener("scroll", close, true);
  }, [open]);
  return (
    <>
      <button ref={button} type="button" className="help" aria-label={`Help: ${about}`} popoverTarget={bubbleId}>
        <SettingsIcon name="info" />
      </button>
      <div
        ref={bubble}
        id={bubbleId}
        popover="auto"
        className="help-bubble"
        style={{ width: WIDTH, ...place }}
        onBeforeToggle={(e) => e.newState === "open" && button.current && setPlace(placeBy(button.current))}
        onToggle={(e) => setOpen(e.newState === "open")}
      >
        <div id={id}>{children}</div>
        {links.map(({ label, url }) => (
          <a key={url} href={url} onClick={openLink}>
            {label}
          </a>
        ))}
        {action && (
          <button type="button" className="close" popoverTarget={bubbleId} popoverTargetAction="hide" onClick={action.run}>
            {action.label}
          </button>
        )}
      </div>
    </>
  );
}
