// The mock back end's answers about sharing Harness (src/sharing.ts): who the window is, the people on the tailnet,
// the owner's devices and the chats. Invites, chats and answers to devices change the scenario's copy, so the dialogs
// can be tried.
import type { Chat, ChatInfo, ChatList, ChatMessage, OpenVote, VoteResult } from "../chat";
import type { Devices, Person, Whoami } from "../sharing";

// A chat as the mock keeps it: what list_chats gives, its messages, the logins invited to it, and its open votes.
export type MockChat = { info: ChatInfo; messages: ChatMessage[]; invited: string[]; votes: OpenVote[] };
export type Shared = { me: Whoami; people: Person[]; devices: Devices; chats: MockChat[]; sharing: boolean };

export const OWNER_ME: Whoami = { access: "full", name: "Will", login: "owner", owner: "Will", mac: "wills-mbp" };
export const GUEST_ME: Whoami = { access: "guest", name: "Daniel", login: "daniel@adeptmind.ai", owner: "Will", mac: "wills-mbp" };

const person = (name: string, login: string, device: string, over: Partial<Person> = {}): Person => ({ name, login, device, online: true, last_seen: null, invited: false, ...over });

export const PEOPLE: Person[] = [
  person("Daniel", "daniel@adeptmind.ai", "daniels-mbp"),
  person("Danielle Okafor", "danielle@adeptmind.ai", "danielles-mbp", { online: false, last_seen: "2026-11-28T09:00:00Z" }),
  person("Priya Shah", "priya@adeptmind.ai", "priyas-mbp"),
  person("Sam Reid", "sam@adeptmind.ai", "sams-mbp"),
];

export const DEVICES: Devices = {
  paired: [{ device: { id: "nPhone", login: "will@adeptmind.ai", name: "wills-iphone", os: "iOS" }, paired_at: "2026-12-02 09:00:00" }],
  requests: [],
};

// `projects` null: the chat's context is All, every project.
const info = (id: number, title: string, projects: string[] | null): ChatInfo => ({ id, title, created_at: "2026-12-01 09:00:00", all: !projects, projects: projects ?? [], view: null, view_seq: 0, recent: [] });
const line = (id: number, chat: number, author: string, name: string, at: string, text: string, kind: ChatMessage["kind"] = "message", vote: VoteResult | null = null): ChatMessage => ({
  id,
  chat_id: chat,
  author,
  name,
  text,
  at: `2026-12-01T${at}:00Z`,
  kind,
  vote,
});

// The most lines a chat's `recent` holds (db/shared.rs RECENT_LIMIT).
const RECENT_LIMIT = 100;
// A chat's info as the back end gives it, with its newest lines by id and author.
const listed = (chat: MockChat): ChatInfo => ({ ...chat.info, recent: chat.messages.slice(-RECENT_LIMIT).map((m) => ({ id: m.id, author: m.author })) });

// In the queue jump chat, a vote the time limit ended before Daniel voted, and one still open that the owner and
// Daniel have voted in.
const FLAG_VOTE: VoteResult = {
  question: "Ship the fix behind a flag first?",
  timed_out: true,
  tallies: [
    { choice: "Yes", voters: ["Will", "Priya"] },
    { choice: "No", voters: [] },
  ],
  missed: ["Daniel"],
};
const OPEN_VOTE: OpenVote = { id: 2, message_id: 8, question: "Should the finished row fade out instead of sliding?", choices: ["Fade", "Slide", "Leave it"], name: "Will", ends_at: "2026-12-01T11:05:00Z", voted: ["owner", "daniel@adeptmind.ai"] };

// Four chats: about the queue jump in Harness (Daniel and Priya invited), the billing launch across Harness and the
// billing API (Daniel, Priya and Sam invited, with three lines the owner has not read), the marketing site's copy
// (nobody yet), and a weekly review whose context is All (nobody yet). Daniel, the guest scenario, is in the first two.
export const CHATS: MockChat[] = [
  {
    info: info(1, "Queue jump", ["harness"]),
    messages: [
      line(1, 1, "daniel@adeptmind.ai", "Daniel", "10:49", "@Claude why `keepOrderUntilGone` and not a stable key on the rows?"),
      line(2, 1, "claude", "Claude", "10:49", "The rows in T103 already have stable keys, so React doesn't remount them. The jump comes from the list sorting again while the finished row is still sliding out. `keepOrderUntilGone` holds the old order until that row is gone.", "claude"),
      line(3, 1, "priya@adeptmind.ai", "Priya", "10:50", "Two finishing at once happens every morning when the overnight items land. I'd like that test too."),
      line(4, 1, "owner", "Will", "10:51", "Good, I'll ask for that test."),
      line(6, 1, "daniel@adeptmind.ai", "Daniel", "10:52", FLAG_VOTE.question),
      line(7, 1, "owner", "Will", "10:57", "", "vote", FLAG_VOTE),
      line(8, 1, "priya@adeptmind.ai", "Priya", "10:58", OPEN_VOTE.question),
    ],
    invited: ["daniel@adeptmind.ai", "priya@adeptmind.ai"],
    votes: [OPEN_VOTE],
  },
  {
    info: info(2, "Billing launch", ["harness", "api"]),
    messages: [
      line(5, 2, "owner", "Will", "11:02", "@Claude which pull requests in the billing API are still open?"),
      line(9, 2, "priya@adeptmind.ai", "Priya", "11:04", "The invoice PDF one is mine; it needs a review."),
      line(10, 2, "sam@adeptmind.ai", "Sam", "11:05", "I can take that review this afternoon."),
      line(11, 2, "daniel@adeptmind.ai", "Daniel", "11:06", "Can we launch before the API docs are done?"),
    ],
    invited: ["daniel@adeptmind.ai", "priya@adeptmind.ai", "sam@adeptmind.ai"],
    votes: [],
  },
  { info: info(3, "Site copy", ["site"]), messages: [], invited: [], votes: [] },
  { info: info(4, "Weekly review", null), messages: [], invited: [], votes: [] },
];

// The projects of the chats `login` is invited to, in the order the chats list them.
export const guestProjects = (chats: MockChat[], login: string) => [...new Set(chats.filter((c) => c.invited.includes(login)).flatMap((c) => c.info.projects))];

export function makeShared(me: Whoami, people: Person[] = [], devices: Devices = { paired: [], requests: [] }, chats: MockChat[] = []): Shared {
  return { me, people: people.map((p) => ({ ...p })), devices: structuredClone(devices), chats: structuredClone(chats), sharing: true };
}

type Args = Record<string, unknown>;

// The sharing commands' answers, reading and changing `s`. A guest lists only the chats they are invited to.
export function sharedAnswers(s: Shared): Record<string, (a: Args) => unknown> {
  const find = (a: Args) => {
    const chat = s.chats.find((c) => c.info.id === a.chat);
    if (!chat) throw `No chat ${String(a.chat)}: it ended, or was never started.`;
    return chat;
  };
  const visible = () => (s.me.access === "guest" ? s.chats.filter((c) => c.invited.includes(s.me.login)) : s.chats);
  const nextId = (ids: number[]) => Math.max(0, ...ids) + 1;
  const post = (chat: MockChat, text: string, kind: ChatMessage["kind"], vote: VoteResult | null = null) => {
    const m: ChatMessage = { id: nextId(s.chats.flatMap((c) => c.messages.map((m) => m.id))), chat_id: chat.info.id, author: s.me.login, name: s.me.name, text, at: new Date().toISOString(), kind, vote };
    chat.messages.push(m);
    return m;
  };
  // The ballots cast in the mock, by vote; a vote closes once the owner and everyone invited to its chat has voted.
  const ballots = new Map<number, { name: string; choice: string }[]>();
  return {
    whoami: () => s.me,
    remote_access: () => ({ on: s.sharing, url: s.sharing ? "http://100.64.0.7:7878/" : null, https_url: s.sharing ? "https://macbook.tail1234.ts.net:7879/" : null, https_error: null, token: "mock-token", error: null }),
    tailnet_people: (a) => s.people.map((p) => ({ ...p, invited: find(a).invited.includes(p.login) })),
    invite_people: (a) => {
      const chat = find(a);
      chat.invited = [...new Set([...chat.invited, ...(a.people as { login: string }[]).map((p) => p.login)])];
    },
    remove_invite: (a) => {
      const chat = find(a);
      chat.invited = chat.invited.filter((l) => l !== a.login);
    },
    device_requests: () => s.devices,
    decide_device: (a) => void s.devices.requests.forEach((r) => r.device.id === a.id && (r.access = a.access as "read" | "refused")),
    remove_device: (a) => {
      s.devices.paired = s.devices.paired.filter((p) => p.device.id !== a.id);
      s.devices.requests = s.devices.requests.filter((r) => r.device.id !== a.id);
    },
    list_chats: (): ChatList => ({ chats: visible().map(listed), sharing: s.sharing }),
    new_chat: (a) => {
      const id = nextId(s.chats.map((c) => c.info.id));
      const chat: MockChat = { info: info(id, String(a.title).trim() || `Chat ${id}`, a.all ? null : (a.projects as string[])), messages: [], invited: [], votes: [] };
      s.chats.push(chat);
      return listed(chat);
    },
    set_chat_context: (a) => {
      const chat = find(a);
      chat.info.all = Boolean(a.all);
      chat.info.projects = a.all ? [] : (a.projects as string[]);
      return listed(chat);
    },
    rename_chat: (a) => {
      const chat = find(a);
      const title = String(a.title).trim();
      if (!title) throw "A chat needs a name.";
      chat.info.title = title;
      return chat.info;
    },
    chat_messages: (a): Chat => {
      const chat = find(a);
      const invites = s.people.filter((p) => chat.invited.includes(p.login)).map((p) => ({ login: p.login, name: p.name.split(" ")[0], added_at: "2026-12-01T09:00:00Z" }));
      return { chat: listed(chat), messages: chat.messages, invites, votes: chat.votes };
    },
    post_chat: (a) => post(find(a), String(a.text), "message"),
    start_vote: (a) => {
      const chat = find(a);
      if (chat.votes.some((v) => v.message_id === a.messageId)) throw "That question is being voted on already.";
      const question = chat.messages.find((m) => m.id === a.messageId)?.text ?? "";
      const ends_at = new Date(Date.now() + Number(a.minutes) * 60_000).toISOString();
      const id = nextId(s.chats.flatMap((c) => c.votes.map((v) => v.id)).concat([...ballots.keys()]));
      const vote: OpenVote = { id, message_id: Number(a.messageId), question, choices: a.choices as string[], name: s.me.name, ends_at, voted: [] };
      chat.votes.push(vote);
      return vote;
    },
    cast_vote: (a) => {
      const chat = find(a);
      const vote = chat.votes.find((v) => v.id === a.voteId);
      if (!vote) throw "That vote has ended.";
      vote.voted.push(s.me.login);
      const cast = [...(ballots.get(vote.id) ?? []), { name: s.me.name, choice: String(a.choice) }];
      ballots.set(vote.id, cast);
      if (!["owner", ...chat.invited].every((login) => vote.voted.includes(login))) return;
      chat.votes = chat.votes.filter((v) => v !== vote);
      const tallies = vote.choices.map((choice) => ({ choice, voters: cast.filter((b) => b.choice === choice).map((b) => b.name) }));
      post(chat, "", "vote", { question: vote.question, timed_out: false, tallies, missed: [] });
    },
    send_chat_to_claude: () => undefined,
    end_chat: (a) => {
      const chat = find(a);
      s.chats = s.chats.filter((c) => c !== chat);
    },
  };
}
