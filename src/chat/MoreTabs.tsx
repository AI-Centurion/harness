import { type RefObject, useLayoutEffect, useRef, useState } from "react";
import { useDismiss } from "../diff/useDismiss";
import { type CollaborateTab } from "./collaborateTab";
import { TabRow } from "./TabRow";

// The space kept under the dropdown, above the window's bottom edge.
const BOTTOM_MARGIN = 8;

// The tabs that do not fit on the Collaborate row: a button at its end, "+14", with an orange dot while any of them has
// one, that drops down a row for each. Picking a row opens it, which brings its tab into the row, and closes the list.
// `button`: the button, for the row to measure.
export function MoreTabs({ tabs, button }: { tabs: CollaborateTab[]; button: RefObject<HTMLButtonElement | null> }) {
  const [open, setOpen] = useState(false);
  const [maxHeight, setMaxHeight] = useState<number>();
  const box = useRef<HTMLDivElement>(null);
  const close = () => setOpen(false);
  useDismiss(open, close, box);
  // As tall as the window leaves under the button, so the list scrolls rather than runs off the screen.
  useLayoutEffect(() => {
    if (open && button.current) setMaxHeight(Math.max(innerHeight - button.current.getBoundingClientRect().bottom - BOTTOM_MARGIN, 120));
  }, [open]);
  const unread = tabs.some((t) => t.unread);
  const label = `${tabs.length} more ${tabs.length === 1 ? "chat" : "chats"}${unread ? ", some unread" : ""}`;
  return (
    <div ref={box} className="chat-tabs-more">
      <button ref={button} className="chat-tabs-more-button" aria-label={label} title={label} aria-haspopup="true" aria-expanded={open} onClick={() => setOpen((o) => !o)}>
        {unread && <span className="chat-tab-dot" />}+{tabs.length}
      </button>
      {open && (
        <ul className="chat-tabs-more-list" aria-label="More chats" style={{ maxHeight }}>
          {tabs.map((t) => (
            <TabRow
              key={t.key}
              tab={t}
              onPick={() => {
                t.onPick();
                close();
              }}
            />
          ))}
        </ul>
      )}
    </div>
  );
}
