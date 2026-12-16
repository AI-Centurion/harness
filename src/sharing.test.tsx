// Sharing Harness with people on the tailnet: the helpers in sharing.ts and the Invite, chat context and new-device dialogs
// (dialogs.tsx), rendered with Tauri's back end mocked.
import { act, fireEvent, render, renderHook, screen, waitFor } from "@testing-library/react";
import { invoke } from "@tauri-apps/api/core";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { ChatContextDialog, DevicePrompt, InviteDialog, NewDeviceDialog } from "./dialogs";
import { OWNER, type DeviceRequest, type Devices, type Person, asking, isReadOnly, lastSeen, matching, useDevices, useWhoami } from "./sharing";
import { CHATS, DEVICES, GUEST_ME, OWNER_ME, PEOPLE } from "./mock/shared";

const QUEUE_JUMP = CHATS[0].info;

type Handler = (args: any) => unknown;
let handlers: Record<string, Handler> = {};
function backend(over: Record<string, Handler> = {}) {
  handlers = over;
  vi.mocked(invoke).mockImplementation((async (cmd: string, args?: unknown) => handlers[cmd]?.(args)) as typeof invoke);
}
const calls = (cmd: string) => vi.mocked(invoke).mock.calls.filter(([c]) => c === cmd).map(([, a]) => a);
const fail = (message: string) => () => {
  throw message;
};
const button = (name: string | RegExp) => screen.getByRole("button", { name }) as HTMLButtonElement;
const dialog = () => document.querySelector("dialog") as HTMLDialogElement;

beforeEach(() => {
  backend();
  HTMLDialogElement.prototype.showModal = function () {
    this.open = true;
  };
  HTMLDialogElement.prototype.close = function () {
    this.open = false;
    this.dispatchEvent(new Event("close"));
  };
});
afterEach(() => vi.useRealTimers());

const NOW = Date.parse("2026-12-01T12:00:00Z");
const someone = (over: Partial<Person> = {}): Person => ({ login: "sam@x.com", name: "Sam", device: "sams-mbp", online: false, last_seen: null, invited: false, ...over });
const request = (over: Partial<DeviceRequest> = {}): DeviceRequest => ({
  device: { id: "nNew", login: "will@x.com", name: "wills-iphone-16", os: "iOS" },
  ip: "100.88.14.2",
  access: "asking",
  asked_at: "2026-12-01 10:00:00",
  ...over,
});

// ---------------------------------------------------------------------------------------------------------------------
// sharing.ts

test("lastSeen says nothing for someone online or never seen, and counts days for the rest", () => {
  expect(lastSeen(someone({ online: true, last_seen: "2026-11-01T00:00:00Z" }), NOW)).toBeNull();
  expect(lastSeen(someone(), NOW)).toBeNull();
  expect(lastSeen(someone({ last_seen: "2026-12-01T08:00:00Z" }), NOW)).toBe("last seen today");
  expect(lastSeen(someone({ last_seen: "2026-11-30T08:00:00Z" }), NOW)).toBe("last seen yesterday");
  expect(lastSeen(someone({ last_seen: "2026-11-28T08:00:00Z" }), NOW)).toBe("last seen 3 days ago");
});

test("matching finds people by name, login or device, ignoring case and spaces around the query", () => {
  expect(matching(PEOPLE, "  ")).toBe(PEOPLE);
  expect(matching(PEOPLE, "DANIEL").map((p) => p.name)).toEqual(["Daniel", "Danielle Okafor"]);
  expect(matching(PEOPLE, "sam@").map((p) => p.name)).toEqual(["Sam Reid"]);
  expect(matching(PEOPLE, "priyas-mbp").map((p) => p.name)).toEqual(["Priya Shah"]);
});

test("asking picks the first device waiting for an answer whose prompt was not closed", () => {
  const devices: Devices = { paired: [], requests: [request({ device: { ...request().device, id: "a" }, access: "read" }), request({ device: { ...request().device, id: "b" } }), request({ device: { ...request().device, id: "c" } })] };
  expect(asking(devices, [])?.device.id).toBe("b");
  expect(asking(devices, ["b"])?.device.id).toBe("c");
  expect(asking(devices, ["b", "c"])).toBeNull();
});

test("isReadOnly is true for anyone but full access", () => {
  expect(isReadOnly(OWNER)).toBe(false);
  expect(isReadOnly(GUEST_ME)).toBe(true);
  expect(isReadOnly({ ...OWNER, access: "none" })).toBe(true);
});

test("useWhoami starts as the owner and takes the back end's answer", async () => {
  backend({ whoami: () => GUEST_ME });
  const { result } = renderHook(() => useWhoami());
  expect(result.current).toBe(OWNER);
  await waitFor(() => expect(result.current).toEqual(GUEST_ME));
});

test("useWhoami stays the owner when the back end fails", async () => {
  backend({ whoami: fail("down") });
  const { result } = renderHook(() => useWhoami());
  await act(async () => {});
  expect(result.current).toBe(OWNER);
  expect(calls("whoami")).toHaveLength(1);
});

test("useDevices asks nothing while off, then every 5 seconds and on reload, keeping the last answer on a failure", async () => {
  vi.useFakeTimers();
  backend({ device_requests: () => DEVICES });
  const { result, rerender } = renderHook(({ on }) => useDevices(on), { initialProps: { on: false } });
  await act(async () => {});
  expect(calls("device_requests")).toHaveLength(0);
  rerender({ on: true });
  await act(async () => {});
  expect(result.current.devices).toEqual(DEVICES);
  handlers.device_requests = fail("down");
  await act(async () => void vi.advanceTimersByTime(5000));
  expect(calls("device_requests")).toHaveLength(2);
  expect(result.current.devices).toEqual(DEVICES);
  await act(async () => result.current.reload());
  expect(calls("device_requests")).toHaveLength(3);
});

// ---------------------------------------------------------------------------------------------------------------------
// InviteDialog

// Daniel and Priya are invited to Queue jump.
function inviteDialog(people: Person[] = PEOPLE.map((p) => ({ ...p, invited: CHATS[0].invited.includes(p.login) })), status: object = { url: "http://100.64.0.7:7878/", https_url: "https://mac.tail1234.ts.net:7879/" }) {
  backend({
    remote_access: () => status,
    tailnet_people: () => people,
    invite_people: (a: { people: { login: string }[] }) => a.people.forEach((x) => people.forEach((p) => p.login === x.login && (p.invited = true))),
    remove_invite: (a: { login: string }) => people.forEach((p) => p.login === a.login && (p.invited = false)),
  });
  const onClose = vi.fn();
  render(<InviteDialog chat={QUEUE_JUMP} onClose={onClose} />);
  return onClose;
}

test("the Invite dialog names its chat, and lists the invited with Remove and everyone else with Invite", async () => {
  inviteDialog();
  expect(dialog().open).toBe(true);
  expect(screen.getByRole("heading", { level: 2 }).textContent).toBe("Invite people to Queue jump");
  expect(calls("tailnet_people")).toEqual([{ chat: 1 }]);
  await screen.findByRole("button", { name: "Remove Daniel" });
  expect(button("Remove Priya Shah")).toBeTruthy();
  expect(button("Invite Sam Reid")).toBeTruthy();
  expect(screen.getByText(/^danielle@adeptmind.ai · last seen \d+ days ago$/)).toBeTruthy();
  expect(screen.getByText("sam@adeptmind.ai")).toBeTruthy();
  expect(screen.queryByText(/sams-mbp/)).toBeNull();
  expect(screen.queryByText("Offline")).toBeNull();
  // Only the people still to invite show a presence column; the invited are name badges.
  expect(screen.getAllByText("Online")).toHaveLength(2);
  expect(screen.getByText("Daniel").closest("li")!.className).toBe("invite-badge");
});

test("the Invite dialog shows the chat's address, and Copy link copies it", async () => {
  const writeText = vi.fn().mockResolvedValue(undefined);
  Object.assign(navigator, { clipboard: { writeText } });
  inviteDialog();
  await screen.findByText("https://mac.tail1234.ts.net:7879/");
  fireEvent.click(button("Copy link"));
  await waitFor(() => expect(writeText).toHaveBeenCalledWith("https://mac.tail1234.ts.net:7879/"));
  await screen.findByTitle("Copied");
});

test("without an HTTPS address the Invite dialog shows the plain one", async () => {
  inviteDialog(undefined, { url: "http://100.64.0.7:7878/", https_url: null });
  await screen.findByText("http://100.64.0.7:7878/");
});

test("when phone access is off the Invite dialog says there is no link, with no Copy link button", async () => {
  inviteDialog(undefined, { url: null, https_url: null });
  await screen.findByText("Phone access is off, so there is no link to share yet.");
  expect(screen.queryByRole("button", { name: "Copy link" })).toBeNull();
});

test("when phone access cannot be read the Invite dialog says there is no link", async () => {
  backend({ tailnet_people: () => [], remote_access: fail("no answer") });
  render(<InviteDialog chat={QUEUE_JUMP} onClose={() => {}} />);
  await screen.findByText("Phone access is off, so there is no link to share yet.");
});

test("Invite invites one person and Remove takes the invite back, each reloading the list", async () => {
  inviteDialog();
  fireEvent.click(await screen.findByRole("button", { name: "Invite Sam Reid" }));
  await screen.findByRole("button", { name: "Remove Sam Reid" });
  expect(calls("invite_people")).toEqual([{ chat: 1, people: [{ login: "sam@adeptmind.ai", name: "Sam Reid" }] }]);
  fireEvent.click(button("Remove Daniel"));
  await screen.findByRole("button", { name: "Invite Daniel" });
  expect(calls("remove_invite")).toEqual([{ chat: 1, login: "daniel@adeptmind.ai" }]);
});

test("two logins with the same name show as one row, and Invite sends both", async () => {
  const day = (d: number) => new Date(Date.now() - d * 86_400_000).toISOString();
  inviteDialog([
    someone({ login: "a@x.com", name: "Alex Kim", last_seen: day(3) }),
    someone({ login: "alex@y.com", name: " alex kim ", last_seen: day(1) }),
    someone({ login: "z@x.com", name: "Zoe", last_seen: null }),
  ]);
  fireEvent.click(await screen.findByRole("button", { name: "Invite Alex Kim" }));
  await screen.findByRole("button", { name: "Remove Alex Kim" });
  expect(screen.getAllByRole("listitem").filter((li) => /Alex Kim/i.test(li.textContent ?? ""))).toHaveLength(1);
  expect(calls("invite_people")).toEqual([{ chat: 1, people: [{ login: "a@x.com", name: "Alex Kim" }, { login: "alex@y.com", name: " alex kim " }] }]);
  expect(screen.getByText("Alex Kim").closest("li")!.title).toBe("a@x.com, alex@y.com · last seen yesterday");
  fireEvent.click(button("Remove Alex Kim"));
  await screen.findByRole("button", { name: "Invite Alex Kim" });
  expect(calls("remove_invite")).toEqual([{ chat: 1, login: "a@x.com" }, { chat: 1, login: "alex@y.com" }]);
});

test("a name is online when any of its logins is, and keeps the later last-seen time when the earlier comes second", async () => {
  const day = (d: number) => new Date(Date.now() - d * 86_400_000).toISOString();
  inviteDialog([
    someone({ login: "a@x.com", name: "Alex", last_seen: day(1) }),
    someone({ login: "b@x.com", name: "Alex", last_seen: day(5) }),
    someone({ login: "c@x.com", name: "Alex", online: true }),
    someone({ login: "d@x.com", name: "Blake", last_seen: day(5) }),
    someone({ login: "e@x.com", name: "Blake", last_seen: null }),
  ]);
  await screen.findByRole("button", { name: "Invite Alex" });
  expect(document.querySelectorAll(".invite-people .presence:not(:empty)")).toHaveLength(1);
  expect(screen.getByText("a@x.com, b@x.com, c@x.com")).toBeTruthy();
  expect(screen.getByText("d@x.com, e@x.com · last seen 5 days ago")).toBeTruthy();
});

test("a search narrows the list and Invite all invites everyone it found", async () => {
  inviteDialog();
  await screen.findByRole("button", { name: "Invite Sam Reid" });
  const search = screen.getByRole("searchbox", { name: "Add someone" });
  fireEvent.change(search, { target: { value: "sam" } });
  expect(screen.queryByRole("button", { name: /Invite all/ })).toBeNull();
  expect(screen.queryByRole("button", { name: "Invite Danielle Okafor" })).toBeNull();
  fireEvent.change(search, { target: { value: "adeptmind" } });
  fireEvent.click(button("Invite all 2"));
  await screen.findByRole("button", { name: "Remove Sam Reid" });
  expect(screen.getByText("Nobody on the network matches “adeptmind”.")).toBeTruthy();
  fireEvent.change(search, { target: { value: "" } });
  expect(screen.getByText("Everyone on the network is invited.")).toBeTruthy();
  expect(calls("invite_people")).toEqual([{ chat: 1, people: [{ login: "danielle@adeptmind.ai", name: "Danielle Okafor" }, { login: "sam@adeptmind.ai", name: "Sam Reid" }] }]);
});

test("the Online switch is off at first, and when on lists only people who are online, together with the search", async () => {
  inviteDialog();
  await screen.findByRole("button", { name: "Invite Sam Reid" });
  const online = screen.getByRole("switch", { name: "Online only" }) as HTMLInputElement;
  expect(online.checked).toBe(false);
  expect(button("Invite Danielle Okafor")).toBeTruthy();
  fireEvent.click(online);
  expect(screen.queryByRole("button", { name: "Invite Danielle Okafor" })).toBeNull();
  expect(button("Invite Sam Reid")).toBeTruthy();
  const search = screen.getByRole("searchbox");
  fireEvent.change(search, { target: { value: "danielle" } });
  expect(screen.getByText("Nobody online matches “danielle”.")).toBeTruthy();
  fireEvent.change(search, { target: { value: "" } });
  fireEvent.click(button("Invite Sam Reid"));
  await screen.findByText("Nobody else is online.");
  fireEvent.click(online);
  expect(button("Invite Danielle Okafor")).toBeTruthy();
});

test("a search that finds nobody says so", async () => {
  inviteDialog();
  await screen.findByRole("button", { name: "Invite Sam Reid" });
  fireEvent.change(screen.getByRole("searchbox"), { target: { value: " zed " } });
  expect(screen.getByText("Nobody on the network matches “zed”.")).toBeTruthy();
});

test("the Invite dialog says when nobody is invited yet, and while Tailscale has not answered", async () => {
  inviteDialog([someone()]);
  expect(screen.getByText("Asking Tailscale…")).toBeTruthy();
  await screen.findByText("Nobody yet.");
});

test("a Tailscale failure shows, with nobody listed", async () => {
  backend({ tailnet_people: fail("Tailscale is not running") });
  render(<InviteDialog chat={QUEUE_JUMP} onClose={() => {}} />);
  await screen.findByText("Tailscale is not running");
  expect(screen.getByText("Nobody yet.")).toBeTruthy();
});

test("a failed invite shows its error and leaves the buttons on", async () => {
  inviteDialog();
  handlers.invite_people = fail("database is locked");
  fireEvent.click(await screen.findByRole("button", { name: "Invite Sam Reid" }));
  await screen.findByText("database is locked");
  expect(button("Invite Sam Reid").disabled).toBe(false);
});

test("on a chat about a list of projects, the Invite dialog says the people invited read only those", () => {
  inviteDialog();
  expect(screen.getByText(/can read the projects in it, and\s+nothing else in Harness/)).toBeTruthy();
  expect(screen.queryByRole("note")).toBeNull();
});

test("on an All chat, the Invite dialog warns that the people invited read every project, including ones added later", () => {
  backend({ tailnet_people: () => [] });
  render(<InviteDialog chat={{ ...QUEUE_JUMP, all: true, projects: [] }} onClose={() => {}} />);
  expect(screen.getByRole("note").textContent).toMatch(/everyone you invite can read every project in Harness, including projects you\s+add later/);
});

test("Done closes the Invite dialog", async () => {
  const onClose = inviteDialog();
  fireEvent.click(button("Done"));
  expect(onClose).toHaveBeenCalled();
});

// ---------------------------------------------------------------------------------------------------------------------
// ChatContextDialog

const PROJECTS = [
  { id: "harness", name: "Harness" },
  { id: "api", name: "Billing API" },
];
const box = (name: string) => screen.getByRole("checkbox", { name }) as HTMLInputElement;

function contextDialog(chat: typeof QUEUE_JUMP | null, start: string[], projects = PROJECTS, startAll = false) {
  const onDone = vi.fn();
  const onClose = vi.fn();
  render(<ChatContextDialog chat={chat} projects={projects} start={start} startAll={startAll} onDone={onDone} onClose={onClose} />);
  return { onDone, onClose };
}

test("a new chat takes a title and the projects ticked, kept in the order they are listed", async () => {
  const started = { ...QUEUE_JUMP, id: 4, title: "Launch", projects: ["harness", "api"] };
  backend({ new_chat: () => started });
  const { onDone, onClose } = contextDialog(null, ["api"]);
  expect(dialog().open).toBe(true);
  expect(screen.getByRole("heading").textContent).toBe("New chat");
  expect(box("Billing API").checked).toBe(true);
  fireEvent.change(screen.getByRole("textbox", { name: "Title" }), { target: { value: "Launch" } });
  fireEvent.click(box("Harness"));
  fireEvent.click(box("Billing API"));
  fireEvent.click(box("Billing API"));
  fireEvent.click(button("Start chat"));
  await waitFor(() => expect(onClose).toHaveBeenCalled());
  expect(calls("new_chat")).toEqual([{ title: "Launch", all: false, projects: ["harness", "api"] }]);
  expect(onDone).toHaveBeenCalledWith(started);
});

test("a chat's projects are changed in place, with no title to give", async () => {
  backend({ set_chat_context: () => ({ ...QUEUE_JUMP, projects: [] }) });
  const { onDone } = contextDialog(QUEUE_JUMP, ["harness"]);
  expect(screen.getByRole("heading").textContent).toBe("Projects in Queue jump");
  expect(screen.queryByRole("textbox", { name: "Title" })).toBeNull();
  fireEvent.click(box("Harness"));
  fireEvent.click(button("Save"));
  await waitFor(() => expect(onDone).toHaveBeenCalled());
  expect(calls("set_chat_context")).toEqual([{ chat: 1, all: false, projects: [] }]);
});

const ALL = "All projects, including ones added later";

test("All, ticked on opening, ticks and locks every project's box, and starts the chat with All", async () => {
  backend({ new_chat: () => ({ ...QUEUE_JUMP, all: true, projects: [] }) });
  const { onDone } = contextDialog(null, ["api"], PROJECTS, true);
  expect(box(ALL).checked).toBe(true);
  for (const name of ["Harness", "Billing API"]) {
    expect(box(name).checked).toBe(true);
    expect(box(name).disabled).toBe(true);
  }
  fireEvent.click(button("Start chat"));
  await waitFor(() => expect(onDone).toHaveBeenCalled());
  expect(calls("new_chat")).toEqual([{ title: "", all: true, projects: ["api"] }]);
});

test("unticking All gives back the projects picked before, and saves them", async () => {
  backend({ set_chat_context: () => QUEUE_JUMP });
  const { onDone } = contextDialog({ ...QUEUE_JUMP, all: true, projects: [] }, ["harness"], PROJECTS, true);
  fireEvent.click(box(ALL));
  expect(box("Harness").checked).toBe(true);
  expect(box("Billing API").checked).toBe(false);
  expect(box("Billing API").disabled).toBe(false);
  fireEvent.click(button("Save"));
  await waitFor(() => expect(onDone).toHaveBeenCalled());
  expect(calls("set_chat_context")).toEqual([{ chat: 1, all: false, projects: ["harness"] }]);
});

test("a failed save shows why, keeps the dialog open and the buttons on", async () => {
  backend({ set_chat_context: fail("Unknown project gone.") });
  const { onDone, onClose } = contextDialog(QUEUE_JUMP, ["harness"]);
  fireEvent.click(button("Save"));
  await screen.findByText("Unknown project gone.");
  expect(dialog().open).toBe(true);
  expect(button("Save").disabled).toBe(false);
  expect(onDone).not.toHaveBeenCalled();
  expect(onClose).not.toHaveBeenCalled();
});

test("with no projects the dialog says so, and Cancel closes it", () => {
  const { onClose } = contextDialog(null, [], []);
  expect(screen.getByText("No projects yet.")).toBeTruthy();
  fireEvent.click(button("Cancel"));
  expect(onClose).toHaveBeenCalled();
  expect(calls("new_chat")).toEqual([]);
});

// ---------------------------------------------------------------------------------------------------------------------
// NewDeviceDialog and DevicePrompt

function deviceDialog(devices: Devices = { ...DEVICES, requests: [request(), request({ device: { id: "nPad", login: "will@x.com", name: "wills-ipad", os: "iPadOS" }, access: "read" })] }) {
  const onDone = vi.fn();
  const onClose = vi.fn();
  render(<NewDeviceDialog request={devices.requests[0]} devices={devices} me={OWNER_ME} onDone={onDone} onClose={onClose} />);
  return { onDone, onClose };
}

test("the new-device dialog shows the device and the owner's devices with their access", () => {
  deviceDialog();
  expect(dialog().open).toBe(true);
  expect(screen.getByText("wills-iphone-16")).toBeTruthy();
  expect(screen.getByText("iOS · signed in to Tailscale as will@x.com · 100.88.14.2")).toBeTruthy();
  expect(screen.getByText("wills-mbp · full access")).toBeTruthy();
  expect(screen.getByText(/^paired .* · full access$/)).toBeTruthy();
  expect(screen.getByText(/^allowed .* · read access$/)).toBeTruthy();
});

test("This Mac needs no name when phone access is off", () => {
  render(<NewDeviceDialog request={request()} devices={{ paired: [], requests: [request()] }} me={OWNER} onDone={() => {}} onClose={() => {}} />);
  expect(screen.getByText("full access")).toBeTruthy();
});

test("Allow read access answers read and closes", async () => {
  const { onDone, onClose } = deviceDialog();
  fireEvent.click(button("Allow read access"));
  await waitFor(() => expect(onClose).toHaveBeenCalled());
  expect(calls("decide_device")).toEqual([{ id: "nNew", access: "read" }]);
  expect(onDone).toHaveBeenCalled();
});

test("Refuse answers refused", async () => {
  const { onClose } = deviceDialog();
  fireEvent.click(button("Refuse"));
  await waitFor(() => expect(onClose).toHaveBeenCalled());
  expect(calls("decide_device")).toEqual([{ id: "nNew", access: "refused" }]);
});

test("Remove takes away a paired device or one with read access, keeping the dialog open", async () => {
  const { onDone, onClose } = deviceDialog();
  fireEvent.click(button("Remove wills-iphone"));
  await waitFor(() => expect(onDone).toHaveBeenCalledTimes(1));
  fireEvent.click(button("Remove wills-ipad"));
  await waitFor(() => expect(onDone).toHaveBeenCalledTimes(2));
  expect(calls("remove_device")).toEqual([{ id: "nPhone" }, { id: "nPad" }]);
  expect(onClose).not.toHaveBeenCalled();
});

test("a failed answer shows its error, and Escape cannot close the dialog while an answer runs", async () => {
  let finish!: () => void;
  backend({ decide_device: () => new Promise<void>((_, reject) => (finish = () => reject("gone"))) });
  const { onClose } = deviceDialog();
  fireEvent.click(button("Refuse"));
  const e = new Event("cancel", { cancelable: true });
  fireEvent(dialog(), e);
  expect(e.defaultPrevented).toBe(true);
  await act(async () => finish());
  expect(screen.getByText("gone")).toBeTruthy();
  expect(onClose).not.toHaveBeenCalled();
  expect(button("Refuse").disabled).toBe(false);
});

test("DevicePrompt asks the owner about a waiting device until answered or closed", async () => {
  const devices: Devices = { paired: [], requests: [request()] };
  backend({ device_requests: () => devices });
  render(<DevicePrompt me={OWNER_ME} />);
  await screen.findByText("A new device wants read access");
  fireEvent.click(button("Allow read access"));
  await waitFor(() => expect(screen.queryByText("A new device wants read access")).toBeNull());
});

test("DevicePrompt asks nothing on a read-only window", async () => {
  backend({ device_requests: () => ({ paired: [], requests: [request()] }) });
  render(<DevicePrompt me={GUEST_ME} />);
  await act(async () => {});
  expect(calls("device_requests")).toHaveLength(0);
  expect(document.querySelector("dialog")).toBeNull();
});
