import { Fragment, useRef } from "react";
import { type CollaborateTab } from "./collaborateTab";
import { MoreTabs } from "./MoreTabs";
import { useTabOverflow } from "./useTabOverflow";

// The Collaborate row: the Slack conversations' tabs, then the chats', on one line. The tabs that do not fit, never
// the open one, go into the more-chats dropdown at the row's end, outside the tab list.
export function ChatTabs({ tabs }: { tabs: CollaborateTab[] }) {
  const bar = useRef<HTMLDivElement>(null);
  const row = useRef<HTMLDivElement>(null);
  const more = useRef<HTMLButtonElement>(null);
  const { shown, measuring } = useTabOverflow(bar, row, more, tabs);
  const hidden = shown ? tabs.filter((t) => !shown.has(t.key)) : [];
  return (
    <div ref={bar} className="chat-tabs-bar">
      <div ref={row} className="chat-tabs" role="tablist" aria-label="Chats" data-measuring={measuring || undefined}>
        {tabs
          .filter((t) => !shown || shown.has(t.key))
          .map((t) => (
            <Fragment key={t.key}>{t.tab}</Fragment>
          ))}
      </div>
      {hidden.length > 0 && <MoreTabs tabs={hidden} button={more} />}
    </div>
  );
}
