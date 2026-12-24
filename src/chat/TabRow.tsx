import { type CollaborateTab } from "./collaborateTab";

// A tab's row in the more-chats dropdown: its dot, icon and name, which open it, then its project count and its end
// button, beside the name so a click on × does not open it.
export function TabRow({ tab, onPick }: { tab: CollaborateTab; onPick: () => void }) {
  return (
    <li className="chat-tab-row">
      <button className="chat-tab-row-pick" onClick={onPick}>
        {tab.dot}
        {tab.icon}
        <span>{tab.name}</span>
      </button>
      {tab.count}
      {tab.end && (
        <button className="chat-tab-icon chat-end" aria-label={tab.end.label} title={tab.end.title} onClick={tab.end.onEnd}>
          ×
        </button>
      )}
    </li>
  );
}
