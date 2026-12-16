import { useLayoutEffect, useRef, useState } from "react";
import { createPortal } from "react-dom";
import { QUALITY_HELP, QualityLabel } from "./QualityLabel";
import { type AskProps } from "./AskControls";

// The phone layout's Production switch: a "⋯" button at the right of the top bar. The menu is portalled to the body, as the sticky top bar's stacking context sits under the terminal's layers.
export function AskMenu({ production, busy, onToggleProduction }: Pick<AskProps, "production" | "busy" | "onToggleProduction">) {
  const [open, setOpen] = useState(false);
  const trigger = useRef<HTMLButtonElement>(null);
  const menu = useRef<HTMLDivElement>(null);
  useLayoutEffect(() => {
    if (!open) return;
    const r = trigger.current!.getBoundingClientRect();
    menu.current!.style.top = `${r.bottom}px`;
    menu.current!.style.right = `${window.innerWidth - r.right}px`;
    menu.current!.querySelector("button")?.focus();
  }, [open]);
  const close = () => {
    setOpen(false);
    trigger.current?.focus();
  };
  return (
    <>
      <button
        ref={trigger}
        className="ask-menu-button"
        aria-label="More"
        aria-haspopup="menu"
        aria-expanded={open}
        onClick={() => setOpen(true)}
      >
        ⋯
      </button>
      {open &&
        createPortal(
          <>
            <div className="menu-backdrop" onClick={close} />
            <div ref={menu} role="menu" aria-label="More" className="menu" onKeyDown={(e) => e.key === "Escape" && close()}>
              {/* Stays open on a flip, so the new state shows. */}
              <button role="menuitemcheckbox" className="quality-switch" aria-checked={production} aria-disabled={busy || undefined} aria-label="Production quality" aria-describedby="quality-help-menu" onClick={() => !busy && onToggleProduction()}>
                <QualityLabel production={production} />
              </button>
              <p id="quality-help-menu" role="none" className="quality-note muted">
                {QUALITY_HELP}
              </p>
            </div>
          </>,
          document.body,
        )}
    </>
  );
}
