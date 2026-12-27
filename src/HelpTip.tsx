import { type ReactNode } from "react";
import { openLink } from "./about/links";
import { SettingsIcon } from "./settings/window/SettingsIcon";
import { useBubble } from "./useBubble";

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
  const { bubbleId, button, bubbleProps } = useBubble();
  return (
    <>
      <button ref={button} type="button" className="help" aria-label={`Help: ${about}`} popoverTarget={bubbleId}>
        <SettingsIcon name="info" />
      </button>
      <div {...bubbleProps}>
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
