// The mock back end's answers about sharing Harness (src/sharing.ts): who the window is, the people on the tailnet,
// the owner's devices and the chats. Invites, chats and answers to devices change the scenario's copy, so the dialogs
// can be tried.
import type { Chat, ChatInfo, ChatList, ChatMessage } from "../chat";
import type { Devices, Person, Whoami } from "../sharing";

// A chat as the mock keeps it: what list_chats gives, its messages, and the logins invited to it.
export type MockChat = { info: ChatInfo; messages: ChatMessage[]; invited: string[] };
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

const info = (id: number, title: string, projects: string[]): ChatInfo => ({ id, title, created_at: "2026-12-01 09:00:00", projects, view: null, view_seq: 0 });
const line = (id: number, chat: number, author: string, name: string, at: string, text: string, kind: ChatMessage["kind"] = "message"): ChatMessage => ({
  id,
  chat_id: chat,
  author,
  name,
  text,
  at: `2026-12-01T${at}:00Z`,
  kind,
});

// Three chats: about the queue jump in Harness (Daniel and Priya invited), the billing launch across Harness and the
// billing API (Daniel invited), and the marketing site's copy (nobody yet). Daniel, the guest scenario, is in the first two.
export const CHATS: MockChat[] = [
  {
    info: info(1, "Queue jump", ["harness"]),
    messages: [
      line(1, 1, "daniel@adeptmind.ai", "Daniel", "10:49", "@Claude why `keepOrderUntilGone` and not a stable key on the rows?"),
      line(2, 1, "claude", "Claude", "10:49", "The rows in T103 already have stable keys, so React doesn't remount them. The jump comes from the list sorting again while the finished row is still sliding out. `keepOrderUntilGone` holds the old order until that row is gone.", "claude"),
      line(3, 1, "priya@adeptmind.ai", "Priya", "10:50", "Two finishing at once happens every morning when the overnight items land. I'd like that test too."),
      line(4, 1, "owner", "Will", "10:51", "Good, I'll ask for that test."),
    ],
    invited: ["daniel@adeptmind.ai", "priya@adeptmind.ai"],
  },
  {
    info: info(2, "Billing launch", ["harness", "api"]),
    messages: [line(5, 2, "owner", "Will", "11:02", "@Claude which pull requests in the billing API are still open?")],
    invited: ["daniel@adeptmind.ai"],
  },
  { info: info(3, "Site copy", ["site"]), messages: [], invited: [] },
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
  return {
    whoami: () => s.me,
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
    list_chats: (): ChatList => ({ chats: visible().map((c) => c.info), sharing: s.sharing }),
    new_chat: (a) => {
      const id = nextId(s.chats.map((c) => c.info.id));
      const chat: MockChat = { info: info(id, String(a.title).trim() || `Chat ${id}`, a.projects as string[]), messages: [], invited: [] };
      s.chats.push(chat);
      return chat.info;
    },
    set_chat_context: (a) => {
      const chat = find(a);
      chat.info.projects = a.projects as string[];
      return chat.info;
    },
    chat_messages: (a): Chat => {
      const chat = find(a);
      const invites = s.people.filter((p) => chat.invited.includes(p.login)).map((p) => ({ login: p.login, name: p.name.split(" ")[0], added_at: "2026-12-01T09:00:00Z" }));
      return { chat: chat.info, messages: chat.messages, invites };
    },
    post_chat: (a) => {
      const chat = find(a);
      const m: ChatMessage = { id: nextId(s.chats.flatMap((c) => c.messages.map((m) => m.id))), chat_id: chat.info.id, author: s.me.login, name: s.me.name, text: String(a.text), at: new Date().toISOString(), kind: "message" };
      chat.messages.push(m);
      return m;
    },
    send_chat_to_claude: () => undefined,
    end_chat: (a) => {
      const chat = find(a);
      s.chats = s.chats.filter((c) => c !== chat);
    },
  };
}
