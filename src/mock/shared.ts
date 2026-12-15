// The mock back end's answers about sharing Harness (src/sharing.ts): who the window is, the people on the tailnet,
// and the owner's devices. Invites and answers to devices change the scenario's copy, so the dialogs can be tried.
import type { Chat, ChatMessage, DeliveryLine, Holding, OpenVote, PaneKind, VoteResult } from "../chat";
import type { Devices, Person, Whoami } from "../sharing";

export type Shared = { me: Whoami; people: Person[]; devices: Devices; chat: Chat };

export const OWNER_ME: Whoami = { access: "full", name: "Will", login: "owner", owner: "Will", mac: "wills-mbp" };
export const GUEST_ME: Whoami = { access: "read", name: "Daniel", login: "daniel@adeptmind.ai", owner: "Will", mac: "wills-mbp" };

const person = (name: string, login: string, device: string, over: Partial<Person> = {}): Person => ({ name, login, device, online: true, last_seen: null, invited: false, ...over });

export const PEOPLE: Person[] = [
  person("Daniel", "daniel@adeptmind.ai", "daniels-mbp", { invited: true }),
  person("Danielle Okafor", "danielle@adeptmind.ai", "danielles-mbp", { online: false, last_seen: "2026-11-28T09:00:00Z" }),
  person("Priya Shah", "priya@adeptmind.ai", "priyas-mbp", { invited: true }),
  person("Sam Reid", "sam@adeptmind.ai", "sams-mbp"),
];

export const DEVICES: Devices = {
  paired: [{ device: { id: "nPhone", login: "will@adeptmind.ai", name: "wills-iphone", os: "iOS" }, paired_at: "2026-12-02 09:00:00" }],
  requests: [],
};

// The chat about the dark mode worker (T100), with the conversation delivered to Claude and Claude's answer.
const DELIVERY: DeliveryLine = { id: 1, kind: "log", key: "sid-dark-mode-toggle", name: "dark-mode-toggle", link: null, entries: 12, last_time: "2026-12-01T10:48:00Z" };
const line = (id: number, author: string, name: string, at: string, text: string, kind: ChatMessage["kind"] = "message", vote: VoteResult | null = null): ChatMessage =>
  ({ id, author, name, text, at: `2026-12-01T${at}:00Z`, kind, delivery: kind === "delivery" || kind === "withdrawn" ? DELIVERY : null, vote });

// A vote the time limit ended before Daniel voted, and one still open that the owner and Daniel have voted in.
const FLAG_VOTE: VoteResult = {
  question: "Ship the toggle behind a flag first?",
  timed_out: true,
  tallies: [
    { choice: "Yes", voters: ["Will", "Priya"] },
    { choice: "No", voters: [] },
  ],
  missed: ["Daniel"],
};
const OPEN_VOTE: OpenVote = { id: 2, message_id: 8, question: "Should the finished row fade out instead of sliding?", choices: ["Fade", "Slide", "Leave it"], name: "Will", ends_at: "2026-12-01T11:05:00Z", voted: ["owner", "daniel@adeptmind.ai"] };

export const CHAT: Chat = {
  messages: [
    line(1, "owner", "Will", "10:48", "", "delivery"),
    line(2, "daniel@adeptmind.ai", "Daniel", "10:49", "@Claude why `keepOrderUntilGone` and not a stable key on the rows?"),
    line(3, "claude", "Claude", "10:49", "The rows in T103 already have stable keys, so React doesn't remount them. The jump comes from the list sorting again while the finished row is still sliding out. `keepOrderUntilGone` holds the old order until that row is gone.", "claude"),
    line(4, "priya@adeptmind.ai", "Priya", "10:50", "Two finishing at once happens every morning when the overnight items land. I'd like that test too."),
    line(5, "owner", "Will", "10:51", "Good, I'll ask for that test."),
    line(6, "daniel@adeptmind.ai", "Daniel", "10:52", FLAG_VOTE.question),
    line(7, "owner", "Will", "10:57", "", "vote", FLAG_VOTE),
    line(8, "priya@adeptmind.ai", "Priya", "10:58", OPEN_VOTE.question),
  ],
  holdings: [{ kind: DELIVERY.kind, key: DELIVERY.key, name: DELIVERY.name, last_time: DELIVERY.last_time }],
  invites: [],
  votes: [OPEN_VOTE],
  sharing: true,
};

export function makeShared(me: Whoami, people: Person[] = [], devices: Devices = { paired: [], requests: [] }, chat: Chat = { messages: [], holdings: [], invites: [], votes: [], sharing: true }): Shared {
  return { me, people: people.map((p) => ({ ...p })), devices: structuredClone(devices), chat: structuredClone(chat) };
}

type Args = Record<string, unknown>;

// The sharing commands' answers, reading and changing `s`.
export function sharedAnswers(s: Shared): Record<string, (a: Args) => unknown> {
  const setInvited = (login: unknown, invited: boolean) => s.people.forEach((p) => p.login === login && (p.invited = invited));
  const post = (text: string, kind: ChatMessage["kind"], delivery: ChatMessage["delivery"] = null, vote: VoteResult | null = null) => {
    const m: ChatMessage = { id: s.chat.messages.length + 1, author: s.me.login, name: s.me.name, text, at: new Date().toISOString(), kind, delivery, vote };
    s.chat.messages.push(m);
    return m;
  };
  // The ballots cast in the mock, by vote; a vote closes once the owner and everyone invited has voted.
  const ballots = new Map<number, { name: string; choice: string }[]>();
  const everyone = () => ["owner", ...s.people.filter((p) => p.invited).map((p) => p.login)];
  return {
    whoami: () => s.me,
    tailnet_people: () => s.people,
    invite_people: (a) => void (a.people as { login: string }[]).forEach((p) => setInvited(p.login, true)),
    remove_invite: (a) => void setInvited(a.login, false),
    device_requests: () => s.devices,
    decide_device: (a) => void s.devices.requests.forEach((r) => r.device.id === a.id && (r.access = a.access as "read" | "refused")),
    remove_device: (a) => {
      s.devices.paired = s.devices.paired.filter((p) => p.device.id !== a.id);
      s.devices.requests = s.devices.requests.filter((r) => r.device.id !== a.id);
    },
    chat_messages: () => ({ ...s.chat, invites: s.people.filter((p) => p.invited).map((p) => ({ login: p.login, name: p.name.split(" ")[0], added_at: "2026-12-01T09:00:00Z" })) }),
    post_chat: (a) => post(String(a.text), "message"),
    // A conversation is delivered again with one more line; anything else Claude has already counts as unchanged, as the
    // mock has no text to compare.
    deliver_to_claude: (a) => {
      const held: Holding = { kind: a.kind as PaneKind, key: String(a.key), name: String(a.name), last_time: new Date().toISOString() };
      const same = (h: Holding) => h.kind === held.kind && h.key === held.key;
      if (held.kind !== "log" && held.kind !== "assistant" && s.chat.holdings.some(same)) throw `Claude has ${held.name} as it is already.`;
      s.chat.holdings = [...s.chat.holdings.filter((h) => !same(h)), held];
      return post("", "delivery", { id: s.chat.messages.length + 1, entries: 1, link: null, ...held });
    },
    withdraw_delivery: (a) => {
      const held = s.chat.holdings.find((h) => h.kind === a.kind && h.key === a.key);
      if (!held) throw "Claude has nothing of that pane.";
      s.chat.holdings = s.chat.holdings.filter((h) => h !== held);
      return post("", "withdrawn", { id: 0, entries: 0, link: null, ...held });
    },
    start_vote: (a) => {
      if (s.chat.votes.some((v) => v.message_id === a.messageId)) throw "That question is being voted on already.";
      const question = s.chat.messages.find((m) => m.id === a.messageId)?.text ?? "";
      const ends_at = new Date(Date.now() + Number(a.minutes) * 60_000).toISOString();
      const vote: OpenVote = { id: s.chat.votes.length + s.chat.messages.length + 1, message_id: Number(a.messageId), question, choices: a.choices as string[], name: s.me.name, ends_at, voted: [] };
      s.chat.votes.push(vote);
      return vote;
    },
    cast_vote: (a) => {
      const vote = s.chat.votes.find((v) => v.id === a.voteId);
      if (!vote) throw "That vote has ended.";
      vote.voted.push(s.me.login);
      const cast = [...(ballots.get(vote.id) ?? []), { name: s.me.name, choice: String(a.choice) }];
      ballots.set(vote.id, cast);
      if (!everyone().every((login) => vote.voted.includes(login))) return;
      s.chat.votes = s.chat.votes.filter((v) => v !== vote);
      const tallies = vote.choices.map((choice) => ({ choice, voters: cast.filter((b) => b.choice === choice).map((b) => b.name) }));
      post("", "vote", null, { question: vote.question, timed_out: false, tallies, missed: [] });
    },
    send_chat_to_claude: () => undefined,
    end_chat: () => {
      s.chat.messages = [];
      s.chat.holdings = [];
      s.chat.votes = [];
      s.people.forEach((p) => (p.invited = false));
    },
  };
}
