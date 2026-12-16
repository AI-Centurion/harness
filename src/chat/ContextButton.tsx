import { ContextIcon } from "../icons";
import { type ChatInfo, type ChatProject } from "./types";

// "All projects", or the projects' names joined with commas, or "no projects".
const contextNames = (chat: ChatInfo, named: ChatProject[]) => (chat.all ? "All projects" : named.map((p) => p.name).join(", ") || "no projects");

// The open tab's context button: the book and "All" or the number of projects, naming them on hover.
export function ContextButton({ chat, named, onClick }: { chat: ChatInfo; named: ChatProject[]; onClick: () => void }) {
  const label = `Chat context: ${contextNames(chat, named)}`;
  return (
    <button className="chat-tab-icon" aria-label={label} title={label} onClick={onClick}>
      <ContextIcon />
      {chat.all ? "All" : named.length}
    </button>
  );
}
