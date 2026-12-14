// The mock back end's answers about sharing Harness (src/sharing.ts): who the window is, the people on the tailnet,
// and the owner's devices. Invites and answers to devices change the scenario's copy, so the dialogs can be tried.
import type { Devices, Person, Whoami } from "../sharing";

export type Shared = { me: Whoami; people: Person[]; devices: Devices };

export const OWNER_ME: Whoami = { access: "full", name: "Will", owner: "Will", mac: "wills-mbp" };
export const GUEST_ME: Whoami = { access: "read", name: "Daniel", owner: "Will", mac: "wills-mbp" };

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

export function makeShared(me: Whoami, people: Person[] = [], devices: Devices = { paired: [], requests: [] }): Shared {
  return { me, people: people.map((p) => ({ ...p })), devices: structuredClone(devices) };
}

type Args = Record<string, unknown>;

// The sharing commands' answers, reading and changing `s`.
export function sharedAnswers(s: Shared): Record<string, (a: Args) => unknown> {
  const setInvited = (login: unknown, invited: boolean) => s.people.forEach((p) => p.login === login && (p.invited = invited));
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
  };
}
