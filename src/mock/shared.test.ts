import { expect, test } from "vitest";
import type { Chat, ChatInfo, ChatList, ChatMessage, OpenVote } from "../chat";
import type { Invite } from "../sharing";
import { phoneUsage } from "./phone";
import { CHATS, DEVICES, GUEST_ME, guestProjects, OWNER_ME, PEOPLE, makeShared, sharedAnswers } from "./shared";

const request = { key: "k-new", name: "Will's iPad", access: "asking" as const, added_at: "2026-12-01T10:00:00Z" };

test("a scenario's sharing starts as copies, so changing one leaves the fixtures alone", () => {
  const s = makeShared(OWNER_ME, PEOPLE, DEVICES, CHATS);
  s.people[0].name = "Dan";
  s.devices.pop();
  s.chats[0].invited.pop();
  expect(PEOPLE[0].name).toBe("Daniel");
  expect(DEVICES).toHaveLength(2);
  expect(CHATS[0].invited).toHaveLength(2);
  expect(makeShared(OWNER_ME)).toEqual({ me: OWNER_ME, people: [], devices: [], chats: [], sharing: true });
});

test("a guest reaches the projects of the chats they are invited to, each once", () => {
  expect(guestProjects(CHATS, GUEST_ME.login)).toEqual(["harness", "api"]);
  expect(guestProjects(CHATS, "nobody@adeptmind.ai")).toEqual([]);
});

test("invites are per chat, and taking one back leaves the other chats alone", () => {
  const s = makeShared(OWNER_ME, PEOPLE, undefined, CHATS);
  const answer = sharedAnswers(s);
  expect(answer.whoami({})).toBe(OWNER_ME);
  const invited = (chat: number) => (answer.invites({ chat }) as Invite[]).map((p) => p.name);
  answer.remove_invite({ chat: 1, login: "priya@adeptmind.ai" });
  expect(invited(1)).toEqual(["Daniel"]);
  expect(invited(2)).toEqual(["Daniel", "Priya", "Sam"]);
  expect(answer.create_invite_link({ chat: 3 })).toMatch(/^https:\/\/relay\.ai-centurion\.io\/m\/.+#invite=3\./);
  expect(() => answer.invites({ chat: 9 })).toThrow("No chat 9: it ended, or was never started.");
});

test("answers to devices and their removal change the owner's devices", () => {
  const s = makeShared(OWNER_ME, [], [DEVICES[0], request, { ...request, key: "other" }]);
  const answer = sharedAnswers(s);
  answer.decide_device({ key: "k-new", access: "read" });
  expect(s.devices.map((d) => d.access)).toEqual(["full", "read", "asking"]);
  answer.remove_device({ key: "k-wills-iphone" });
  answer.remove_device({ key: "other" });
  expect(answer.list_devices({})).toEqual([{ ...request, access: "read" }]);
});

test("each paired phone has relayed a share of the daily quota, and phones still asking have no line", () => {
  const s = makeShared(OWNER_ME, [], [...DEVICES, request]);
  const now = Date.UTC(2026, 11, 1, 19);
  const usage = phoneUsage(s, now);
  expect(usage.map((u) => [u.name, Math.round((u.bytes / u.quota) * 100)])).toEqual([["Will's iPhone", 62], ["Pixel 10", 8]]);
  expect(usage[0].resetsAt).toBe(Date.UTC(2026, 11, 2) / 1000);
  expect(phoneUsage(makeShared(OWNER_ME), now)).toEqual([]);
});

test("the owner lists every chat, a guest only theirs", () => {
  const ids = (me: typeof OWNER_ME) => (sharedAnswers(makeShared(me, PEOPLE, undefined, CHATS)).list_chats({}) as ChatList).chats.map((c) => c.id);
  expect(ids(OWNER_ME)).toEqual([1, 2, 3, 4]);
  expect(ids(GUEST_ME)).toEqual([1, 2]);
  const billing = (sharedAnswers(makeShared(OWNER_ME, PEOPLE, undefined, CHATS)).list_chats({}) as ChatList).chats[1];
  expect(billing.recent).toEqual([
    { id: 5, author: "owner" },
    { id: 9, author: "priya@adeptmind.ai" },
    { id: 10, author: "sam@adeptmind.ai" },
    { id: 11, author: "daniel@adeptmind.ai" },
  ]);
  expect((sharedAnswers(makeShared(OWNER_ME)).list_chats({}) as ChatList).sharing).toBe(true);
});

test("a new chat takes the title given, or Chat and its number, and the projects picked or All; its context can change", () => {
  const s = makeShared(OWNER_ME, PEOPLE, undefined, CHATS);
  const answer = sharedAnswers(s);
  expect(answer.new_chat({ title: " Pricing ", all: false, projects: ["api"] })).toMatchObject({ id: 5, title: "Pricing", all: false, projects: ["api"] });
  expect(answer.new_chat({ title: "", all: true, projects: ["api"] })).toMatchObject({ id: 6, title: "Chat 6", all: true, projects: [] });
  expect(sharedAnswers(makeShared(OWNER_ME)).new_chat({ title: "", all: false, projects: [] })).toMatchObject({ id: 1, title: "Chat 1" });
  expect(answer.set_chat_context({ chat: 6, all: false, projects: ["site", "api"] })).toMatchObject({ all: false, projects: ["site", "api"] });
  expect(answer.set_chat_context({ chat: 5, all: true, projects: ["api"] })).toMatchObject({ all: true, projects: [] });
  expect((answer.list_chats({}) as ChatList).chats.map((c) => c.title)).toEqual(["Queue jump", "Billing launch", "Site copy", "Weekly review", "Pricing", "Chat 6"]);
});

test("each chat has its own messages and invites, and a post goes to the chat named", () => {
  const s = makeShared(GUEST_ME, PEOPLE, undefined, CHATS);
  const answer = sharedAnswers(s);
  const chat = (id: number) => answer.chat_messages({ chat: id }) as Chat;
  expect(chat(1).invites.map((i) => [i.login, i.name])).toEqual([["daniel@adeptmind.ai", "Daniel"], ["priya@adeptmind.ai", "Priya"]]);
  expect(chat(2).messages).toHaveLength(4);
  expect(answer.post_chat({ chat: 2, text: "hello" })).toMatchObject({ id: 12, chat_id: 2, author: "daniel@adeptmind.ai", name: "Daniel", text: "hello", kind: "message" });
  expect(chat(2).messages.map((m: ChatMessage) => m.text).slice(-2)).toEqual(["Can we launch before the API docs are done?", "hello"]);
  expect(chat(2).chat.recent.at(-1)).toEqual({ id: 12, author: "daniel@adeptmind.ai" });
  expect(chat(1).messages).toHaveLength(7);
  expect(answer.send_chat_to_claude({ id: 2, pane: "%3" })).toBeUndefined();
  expect(CHATS[1].messages).toHaveLength(4);
});

test("renaming a chat trims its title, and refuses a blank one", () => {
  const answer = sharedAnswers(makeShared(OWNER_ME, PEOPLE, DEVICES, CHATS));
  expect(answer.rename_chat({ chat: 2, title: " Billing v2 " })).toMatchObject({ id: 2, title: "Billing v2" });
  expect(() => answer.rename_chat({ chat: 2, title: "  " })).toThrow("A chat needs a name.");
  expect((answer.list_chats({}) as ChatList).chats.map((c) => c.title)).toEqual(["Queue jump", "Billing v2", "Site copy", "Weekly review"]);
  expect(CHATS[1].info.title).toBe("Billing launch");
});

test("ending a chat removes it and leaves the others", () => {
  const s = makeShared(OWNER_ME, PEOPLE, DEVICES, CHATS);
  const answer = sharedAnswers(s);
  expect(answer.end_chat({ chat: 1 })).toBeUndefined();
  expect((answer.list_chats({}) as ChatList).chats.map((c) => c.id)).toEqual([2, 3, 4]);
  expect(() => answer.chat_messages({ chat: 1 })).toThrow("No chat 1");
  expect(CHATS).toHaveLength(4);
});

test("a vote started in a chat asks for ballots and posts its result in that chat once the owner and everyone invited to it has voted", () => {
  const s = makeShared(OWNER_ME, PEOPLE, undefined, CHATS);
  const answer = sharedAnswers(s);
  const chat = (id: number) => answer.chat_messages({ chat: id }) as Chat;
  expect(() => answer.start_vote({ chat: 1, messageId: 8, choices: ["A", "B"], minutes: 5 })).toThrow("already");
  const vote = answer.start_vote({ chat: 1, messageId: 6, choices: ["Yes", "No"], minutes: 5 }) as OpenVote;
  expect(vote).toMatchObject({ id: 3, message_id: 6, question: "Ship the fix behind a flag first?", choices: ["Yes", "No"], name: "Will", voted: [] });
  expect(answer.start_vote({ chat: 2, messageId: 99, choices: ["Yes", "No"], minutes: 5 })).toMatchObject({ id: 4, question: "" });
  expect(() => answer.cast_vote({ chat: 2, voteId: vote.id, choice: "Yes" })).toThrow("ended");
  answer.cast_vote({ chat: 1, voteId: vote.id, choice: "Yes" });
  s.me = GUEST_ME;
  answer.cast_vote({ chat: 1, voteId: vote.id, choice: "No" });
  expect(chat(1).votes.some((v) => v.id === vote.id)).toBe(true);
  s.me = { ...GUEST_ME, login: "priya@adeptmind.ai", name: "Priya" };
  answer.cast_vote({ chat: 1, voteId: vote.id, choice: "Yes" });
  expect(chat(1).votes.some((v) => v.id === vote.id)).toBe(false);
  expect(chat(1).messages.at(-1)).toMatchObject({ chat_id: 1, kind: "vote", vote: { question: "Ship the fix behind a flag first?", timed_out: false, tallies: [{ choice: "Yes", voters: ["Will", "Priya"] }, { choice: "No", voters: ["Daniel"] }], missed: [] } });
  expect(chat(2).votes.map((v) => v.id)).toEqual([4]);
  expect(() => answer.cast_vote({ chat: 1, voteId: vote.id, choice: "Yes" })).toThrow("ended");
  expect(CHATS[0].votes).toHaveLength(1);
});

test("phone access and the relay link are on while sharing is on, and off while it is off", () => {
  const s = makeShared(OWNER_ME);
  const answer = sharedAnswers(s);
  expect(answer.remote_access({})).toMatchObject({ on: true, sharing: true, relay: { state: "connected", error: null, retryIn: null }, relayOrigin: "https://relay.ai-centurion.io" });
  expect(answer.pairing_link({ access: "read" })).toContain("#pair=");
  s.sharing = false;
  expect(answer.remote_access({})).toMatchObject({ on: false, relay: { state: "off" } });
});

test("setting up an own relay moves the room to it until the shared relay is chosen again", () => {
  const answer = sharedAnswers(makeShared(OWNER_ME));
  expect(answer.set_up_own_relay({})).toMatchObject({ relayOrigin: "https://harness-relay.harness-1a2b3c4d.workers.dev", ownRelay: { account: "Will's Account" } });
  expect(answer.use_shared_relay({})).toMatchObject({ relayOrigin: "https://relay.ai-centurion.io", ownRelay: { account: null } });
});

test("the phones getting notifications are listed until removed", () => {
  const answer = sharedAnswers(makeShared(OWNER_ME));
  expect(answer.push_phones({})).toEqual([{ id: 1, label: "iPhone (Safari)", added_at: "2026-03-02T09:00:00Z" }]);
  answer.remove_push_phone({ id: 1 });
  expect(answer.push_phones({})).toEqual([]);
});
