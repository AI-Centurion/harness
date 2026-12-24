import { type ReactNode } from "react";

// The end button of a tab's row in the more-chats dropdown.
export type TabEnd = { label: string; title: string; onEnd: () => void };

// One tab of the Collaborate row, a Slack conversation's or a chat's. `key` keeps the two kinds' ids apart. `tab` is
// the tab itself; `dot`, `icon`, `count`, `onPick` and `end` draw its row in the more-chats dropdown, where it goes when
// the row is full. `unread`: whether its dot shows, which puts one on the more-chats button while it is in the dropdown.
export type CollaborateTab = {
  key: string;
  name: string;
  selected: boolean;
  unread: boolean;
  tab: ReactNode;
  dot: ReactNode;
  icon: ReactNode;
  count: ReactNode;
  onPick: () => void;
  end?: TabEnd;
};
