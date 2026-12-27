import { type MouseEvent, useRef } from "react";
import { WARNING_PATH } from "../diff/MarkIcon";
import { useBubble } from "../useBubble";

// A warning triangle on the Pull requests or Work heading while a folder's repository or pull requests could not be
// loaded, or a clean-up after a merge failed. Hovering shows the messages, each after its repositories; a click or tap
// keeps them open until a click elsewhere. Nothing while there are none.
export function PrErrorsWarning({ errors }: { errors: { repositories: string; message: string }[] }) {
  const { bubbleId, button, bubble, bubbleProps } = useBubble();
  // Whether the bubble is open only because the pointer is over the button: leaving closes it, a click keeps it.
  const byHover = useRef(false);
  if (!errors.length) return null;
  const hover = (enter: boolean) => {
    if (enter && !bubble.current?.matches(":popover-open")) {
      byHover.current = true;
      bubble.current?.showPopover();
    } else if (!enter && byHover.current) {
      byHover.current = false;
      bubble.current?.hidePopover();
    }
  };
  // A click on a bubble the pointer opened keeps it open, instead of the button's toggle closing it.
  const keep = (e: MouseEvent) => {
    if (!byHover.current) return;
    byHover.current = false;
    e.preventDefault();
  };
  return (
    <>
      <button ref={button} type="button" className="load-warning" aria-label="Pull request errors" popoverTarget={bubbleId} onMouseEnter={() => hover(true)} onMouseLeave={() => hover(false)} onClick={keep}>
        <svg className="mark failed" viewBox="0 0 12 12" aria-hidden="true" fill="none" stroke="currentColor" strokeWidth="1.6" strokeLinecap="round" strokeLinejoin="round">
          <path d={WARNING_PATH} />
        </svg>
      </button>
      <div {...bubbleProps}>
        {errors.map(({ repositories, message }) => (
          <p key={message}>
            <strong>{repositories}</strong> {message}
          </p>
        ))}
      </div>
    </>
  );
}
