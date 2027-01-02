// What a Slack, WhatsApp or text conversation has of its Claude: `agent_item`, the queue item the user brought Claude in
// as, while it runs, and `projects`, the ids of the projects it is about.
export type ConversationWithClaude = { id: number; unread: number; projects: string[]; agent_item: number | null };
