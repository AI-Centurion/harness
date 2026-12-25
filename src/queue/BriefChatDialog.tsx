import { itemTitle, type Project, type QueueItem } from "../util";
import type { ChatStarter } from "../diff";
import { NewItemDialog } from "./NewItemDialog";

// The New chat dialog for a conversation about the item: what it asked for, its brief, its branch and its pull request
// go ahead of what the user types.
export function BriefChatDialog({ item, projects, brief, chat, onClose }: { item: QueueItem; projects: Project[]; brief: string | null; chat: ChatStarter; onClose: () => void }) {
  const title = itemTitle(item);
  return (
    <NewItemDialog
      project={item.project_id}
      name={projects.find((p) => p.id === item.project_id)?.name ?? ""}
      talk
      subject={`T${item.id} ${title}`}
      draft={`talk:item:${item.id}`}
      error={chat.error}
      onAdd={(text, images, model) => chat.onStart(`${chatPreamble(item, title, brief)}\n\n${text}`, images, model)}
      onClose={onClose}
    />
  );
}

// What the item is and where it stands: its state (or that it is archived), its branch, its pull request and the
// error that stopped it, then what was asked for and the brief when it has one.
const chatPreamble = (item: QueueItem, title: string, brief: string | null) =>
  [
    `About queue item T${item.id} (${title}), ${item.archived_at ? "archived " : ""}in state ${item.state}${item.branch ? `, branch ${item.branch}` : ""}${item.pr_number ? `, pull request #${item.pr_number}${item.pr_url ? ` (${item.pr_url})` : ""}` : ""}.`,
    item.error && `Its error:\n${item.error}`,
    `What was asked for:\n${item.text}`,
    brief ? `The brief:\n${brief}` : "It has no brief.",
  ]
    .filter(Boolean)
    .join("\n\n");
