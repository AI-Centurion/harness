import { PersonIcon } from "../icons";
import { type ChatInfo } from "./types";

// The open tab's people button: the person and how many are in the chat, Claude counted.
export function PeopleButton({ chat, count, onClick }: { chat: ChatInfo; count: number; onClick: () => void }) {
  return (
    <button className="chat-tab-icon" aria-label={`People in ${chat.title}: ${count}`} title="People in the chat" onClick={onClick}>
      <PersonIcon />
      {count}
    </button>
  );
}
