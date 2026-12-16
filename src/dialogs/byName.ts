import { type Person } from "../sharing";

// Everyone who shows under one display name: one row in the Invite dialog. `login` lists every member's login.
export type Group = Person & { members: Person[] };

// Display names that differ only in case or surrounding space are the same name.
export const nameKey = (name: string) => name.trim().toLowerCase();

// The latest of two last-seen times; either may be missing.
export const later = (a: string | null, b: string | null) => (a && b ? (Date.parse(a) >= Date.parse(b) ? a : b) : (a ?? b));

// One group per display name, trimmed and compared ignoring case. The group is online or invited if any member is, and
// was last seen when its latest member was.
export function byName(people: Person[]): Group[] {
  const groups = new Map<string, Person[]>();
  for (const p of people) {
    const key = nameKey(p.name);
    groups.set(key, [...(groups.get(key) ?? []), p]);
  }
  return [...groups.values()].map((members) => ({
    ...members[0],
    login: members.map((m) => m.login).join(", "),
    device: members.map((m) => m.device).join(" "),
    online: members.some((m) => m.online),
    last_seen: members.reduce<string | null>((latest, m) => later(latest, m.last_seen), null),
    invited: members.some((m) => m.invited),
    members,
  }));
}
