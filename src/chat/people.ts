import { isReadOnly, type Whoami } from "../sharing";
import { type Invite } from "./types";

export const ownerName = (me: Whoami) => me.owner || (isReadOnly(me) ? "" : me.name) || "Owner";

// The colour a person's name and chip dot take: the owner's, Claude's, or one of four for the people invited.
export function tone(author: string, invites: Invite[]) {
  if (author === "owner" || author === "claude") return author;
  const n = invites.findIndex((i) => i.login === author);
  return n < 0 ? "guest" : `guest-${n % 4}`;
}

export type ChatPerson = { login: string; name: string; note: string; tone: string };

// Everyone in the chat but Claude: the owner, then the people invited.
export function chatPeople(me: Whoami, invites: Invite[]): ChatPerson[] {
  const host = { login: "owner", name: ownerName(me), note: "host", tone: "owner" };
  const guests = invites.map((i) => ({ login: i.login, name: i.name, note: "", tone: tone(i.login, invites) }));
  return [host, ...guests];
}

// "Message Daniel and Priya · @Claude to ask Claude", naming everyone else in the chat.
export function placeholder(me: Whoami, people: ChatPerson[]) {
  const others = people.filter((p) => p.login !== me.login).map((p) => p.name);
  const names = others.length > 1 ? `${others.slice(0, -1).join(", ")} and ${others[others.length - 1]}` : others[0] ?? "the chat";
  return `Message ${names} · @Claude to ask Claude`;
}
