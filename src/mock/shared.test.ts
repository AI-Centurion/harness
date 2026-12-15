import { expect, test } from "vitest";
import type { Chat } from "../chat";
import { CHAT, DEVICES, GUEST_ME, OWNER_ME, PEOPLE, makeShared, sharedAnswers } from "./shared";

const request = { device: { id: "nNew", login: "will@x.com", name: "wills-iphone-16", os: "iOS" }, ip: "100.88.14.2", access: "asking" as const, asked_at: "2026-12-01 10:00:00" };

test("a scenario's sharing starts as copies, so changing one leaves the fixtures alone", () => {
  const s = makeShared(OWNER_ME, PEOPLE, DEVICES);
  s.people[0].invited = false;
  s.devices.paired.pop();
  expect(PEOPLE[0].invited).toBe(true);
  expect(DEVICES.paired).toHaveLength(1);
  expect(makeShared(OWNER_ME)).toEqual({ me: OWNER_ME, people: [], devices: { paired: [], requests: [] }, chat: { messages: [], holdings: [], invites: [], votes: [], sharing: true } });
});

test("invites and their removal change who is invited", () => {
  const s = makeShared(OWNER_ME, PEOPLE);
  const answer = sharedAnswers(s);
  expect(answer.whoami({})).toBe(OWNER_ME);
  answer.invite_people({ people: [{ login: "sam@adeptmind.ai", name: "Sam Reid" }] });
  answer.remove_invite({ login: "daniel@adeptmind.ai" });
  const invited = (answer.tailnet_people({}) as typeof PEOPLE).filter((p) => p.invited).map((p) => p.name);
  expect(invited).toEqual(["Priya Shah", "Sam Reid"]);
});

test("answers to devices and their removal change the owner's devices", () => {
  const s = makeShared(OWNER_ME, [], { ...DEVICES, requests: [request, { ...request, device: { ...request.device, id: "other" } }] });
  const answer = sharedAnswers(s);
  answer.decide_device({ id: "nNew", access: "read" });
  expect(s.devices.requests.map((r) => r.access)).toEqual(["read", "asking"]);
  answer.remove_device({ id: "nPhone" });
  answer.remove_device({ id: "other" });
  expect(answer.device_requests({})).toEqual({ paired: [], requests: [{ ...request, access: "read" }] });
});

test("the chat lists the people invited, and posts, deliveries and withdrawals change it", () => {
  const s = makeShared(GUEST_ME, PEOPLE, undefined, CHAT);
  const answer = sharedAnswers(s);
  const chat = () => answer.chat_messages({}) as Chat;
  expect(chat().invites.map((i) => [i.login, i.name])).toEqual([["daniel@adeptmind.ai", "Daniel"], ["priya@adeptmind.ai", "Priya"]]);
  expect(answer.post_chat({ text: "hello" })).toMatchObject({ id: 9, author: "daniel@adeptmind.ai", name: "Daniel", text: "hello", kind: "message", delivery: null });
  answer.deliver_to_claude({ kind: "log", key: "s2/t2", name: "Other" });
  answer.deliver_to_claude({ kind: "log", key: "s2/t2", name: "Other" });
  answer.deliver_to_claude({ kind: "brief", key: "103", name: "Fix the queue jump" });
  expect(() => answer.deliver_to_claude({ kind: "brief", key: "103", name: "Fix the queue jump" })).toThrow("Claude has Fix the queue jump as it is already.");
  expect(chat().holdings.map((h) => h.name)).toEqual(["dark-mode-toggle", "Other", "Fix the queue jump"]);
  expect(answer.withdraw_delivery({ kind: "log", key: "s2/t2" })).toMatchObject({ kind: "withdrawn", delivery: { kind: "log", name: "Other" } });
  expect(() => answer.withdraw_delivery({ kind: "log", key: "s2/t2" })).toThrow("Claude has nothing of that pane.");
  expect(chat().messages.map((m) => m.kind).slice(8)).toEqual(["message", "delivery", "delivery", "delivery", "withdrawn"]);
  expect(answer.send_chat_to_claude({ id: 3, pane: "%3" })).toBeUndefined();
  expect(CHAT.messages).toHaveLength(8);
});

test("ending the chat empties it and takes back every invite", () => {
  const s = makeShared(OWNER_ME, PEOPLE, DEVICES, CHAT);
  const answer = sharedAnswers(s);
  expect(answer.end_chat({})).toBeUndefined();
  expect(answer.chat_messages({})).toEqual({ messages: [], holdings: [], invites: [], votes: [], sharing: true });
  expect(s.devices.paired).toHaveLength(1);
  expect(CHAT.messages).toHaveLength(8);
});

test("a vote started in the mock asks for ballots and posts its result once the owner and everyone invited has voted", () => {
  const s = makeShared(OWNER_ME, PEOPLE, undefined, CHAT);
  const answer = sharedAnswers(s);
  const chat = () => answer.chat_messages({}) as Chat;
  expect(() => answer.start_vote({ messageId: 8, choices: ["A", "B"], minutes: 5 })).toThrow("already");
  const vote = answer.start_vote({ messageId: 6, choices: ["Yes", "No"], minutes: 5 }) as Chat["votes"][number];
  expect(vote).toMatchObject({ message_id: 6, question: "Ship the toggle behind a flag first?", choices: ["Yes", "No"], name: "Will", voted: [] });
  expect(answer.start_vote({ messageId: 99, choices: ["Yes", "No"], minutes: 5 })).toMatchObject({ question: "" });
  answer.cast_vote({ voteId: vote.id, choice: "Yes" });
  s.me = { ...GUEST_ME, login: "daniel@adeptmind.ai" };
  answer.cast_vote({ voteId: vote.id, choice: "No" });
  expect(chat().votes.some((v) => v.id === vote.id)).toBe(true);
  s.me = { ...GUEST_ME, login: "priya@adeptmind.ai", name: "Priya" };
  answer.cast_vote({ voteId: vote.id, choice: "Yes" });
  expect(chat().votes.some((v) => v.id === vote.id)).toBe(false);
  expect(chat().messages.at(-1)!.vote).toEqual({ question: "Ship the toggle behind a flag first?", timed_out: false, tallies: [{ choice: "Yes", voters: ["Will", "Priya"] }, { choice: "No", voters: ["Daniel"] }], missed: [] });
  expect(() => answer.cast_vote({ voteId: vote.id, choice: "Yes" })).toThrow("ended");
});
