import { expect, test } from "vitest";
import { NO_CHATS, chatPeople, chatShown, contextProjects, hhmm, placeholder, tone, withQueueLinks } from "../chat";
import { GUEST_ME, OWNER_ME } from "../mock/shared";
import { QUEUE_LINK } from "../util";
import { INVITES, BILLING, LIST, PROJECTS } from "./chat.helpers";

test("the owner sees the chats unless sharing is switched off; a guest always does", () => {
  expect(chatShown(OWNER_ME, NO_CHATS)).toBe(false);
  expect(chatShown(OWNER_ME, LIST)).toBe(true);
  expect(chatShown(GUEST_ME, NO_CHATS)).toBe(true);
});

test("a chat's projects are named in its order, leaving out any this window cannot see", () => {
  expect(contextProjects({ ...BILLING, projects: ["api", "gone", "harness"] }, PROJECTS)).toEqual([PROJECTS[1], PROJECTS[0]]);
});

test("each author has a tone: the owner's, Claude's, one of four for the people invited, or a plain one", () => {
  const five = [...INVITES, ...["c", "d", "e"].map((l) => ({ login: l, name: l, added_at: "" }))];
  expect(tone("owner", five)).toBe("owner");
  expect(tone("claude", five)).toBe("claude");
  expect(five.map((i) => tone(i.login, five))).toEqual(["guest-0", "guest-1", "guest-2", "guest-3", "guest-0"]);
  expect(tone("gone@x.com", five)).toBe("guest");
});

test("the people are the host, then the people invited, with notes for the reader", () => {
  expect(chatPeople(OWNER_ME, INVITES).map((p) => `${p.name} ${p.note} ${p.tone}`)).toEqual(["Will host owner", "Daniel  guest-0", "Priya  guest-1"]);
  expect(chatPeople(GUEST_ME, INVITES).map((p) => `${p.name} ${p.note}`)).toEqual(["Will host", "Daniel ", "Priya "]);
});

test("the host is named from whoami, else the owner's own name, else Owner", () => {
  expect(chatPeople({ ...GUEST_ME, owner: "" }, [])[0].name).toBe("Owner");
  expect(chatPeople({ ...OWNER_ME, owner: "" }, [])[0].name).toBe("Will");
  expect(chatPeople({ ...OWNER_ME, owner: "", name: "" }, [])[0].name).toBe("Owner");
});

test("the placeholder names everyone else in the chat", () => {
  expect(placeholder(OWNER_ME, chatPeople(OWNER_ME, INVITES))).toBe("Message Daniel and Priya · @Claude to ask Claude");
  expect(placeholder(OWNER_ME, chatPeople(OWNER_ME, [...INVITES, { login: "s", name: "Sam", added_at: "" }]))).toBe("Message Daniel, Priya and Sam · @Claude to ask Claude");
  expect(placeholder(GUEST_ME, chatPeople(GUEST_ME, INVITES.slice(0, 1)))).toBe("Message Will · @Claude to ask Claude");
  expect(placeholder(OWNER_ME, chatPeople(OWNER_ME, []))).toBe("Message the chat · @Claude to ask Claude");
});

test("times show as hours and minutes, and nothing for a bad one", () => {
  expect(hhmm("2026-12-01T09:05:00Z")).toBe(new Date("2026-12-01T09:05:00Z").toTimeString().slice(0, 5));
  expect(hhmm("not a time")).toBe("");
});

test("item numbers become links, except in code and inside other words or links", () => {
  expect(withQueueLinks("see T103 and T7.")).toBe(`see [T103](${QUEUE_LINK}103) and [T7](${QUEUE_LINK}7).`);
  expect(withQueueLinks("`T103` and\n```\nT104\n```\nAT105 [T106](x) /T107")).toBe("`T103` and\n```\nT104\n```\nAT105 [T106](x) /T107");
});
