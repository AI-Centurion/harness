import { type Project, type QueueItem } from "../util";
import type { ChatStarter } from "../diff";
import { ChatButton } from "./ChatButton";
import { useBrief } from "./useBrief";

// The Chat button for a queue item shown without its brief, such as on its worker's page or once archived: it reads
// the brief itself.
export function ItemChatButton({ item, projects, chat }: { item: QueueItem; projects: Project[]; chat: ChatStarter }) {
  const brief = useBrief(item);
  return <ChatButton item={item} projects={projects} brief={brief} chat={chat} busy={false} />;
}
