// The sidebar's version line (about.tsx), rendered with the transport mocked: the update states and the upgrade
// button, the What's new popover, the status orb and its dialog, and the About dialog with its Restart button.
import { act, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { Updates } from "./about";
import { checkConnection, invoke, poll } from "./transport";

// isRemote is read through a getter so each test can switch between the Mac and the phone.
const env = vi.hoisted(() => ({ remote: false, reachable: true }));
vi.mock("./transport", () => ({
  get isRemote() {
    return env.remote;
  },
  invoke: vi.fn(),
  poll: vi.fn(),
  checkConnection: vi.fn(async () => {}),
  connection: { reachable: () => env.reachable },
}));

type Handler = (args: any) => unknown;
// Each command answers from `handlers`, for invoke and poll alike; a handler that throws rejects. Unlisted commands
// never answer.
let handlers: Record<string, Handler> = {};
function backend(over: Record<string, Handler>) {
  handlers = over;
}
const answer = async (cmd: string, args?: unknown) => (cmd in handlers ? handlers[cmd](args) : new Promise(() => {}));
const calls = (cmd: string) => [...vi.mocked(invoke).mock.calls, ...vi.mocked(poll).mock.calls].filter(([c]) => c === cmd);
const fail = (message: string) => () => {
  throw message;
};
// A promise the test settles by hand, for what shows while a command is still running.
function later<T = unknown>() {
  let resolve!: (v: T) => void;
  let reject!: (e: unknown) => void;
  const promise = new Promise<T>((res, rej) => ((resolve = res), (reject = rej)));
  return { promise, resolve, reject };
}

let hidden = false;
beforeEach(() => {
  handlers = {};
  env.remote = false;
  env.reachable = true;
  hidden = false;
  Object.defineProperty(document, "hidden", { configurable: true, get: () => hidden });
  vi.mocked(invoke).mockImplementation(answer as typeof invoke);
  vi.mocked(poll).mockImplementation(answer as typeof poll);
  // jsdom has no modal dialogs; close fires `close` as a browser does.
  HTMLDialogElement.prototype.showModal = function () {
    this.open = true;
  };
  HTMLDialogElement.prototype.close = function () {
    this.open = false;
    this.dispatchEvent(new Event("close"));
  };
});
afterEach(() => {
  vi.useRealTimers();
  vi.restoreAllMocks();
});

const button = (name: string | RegExp) => screen.getByRole("button", { name }) as HTMLButtonElement;
const status = () => screen.getByRole("status");
const popover = () => document.getElementById("whats-new") as HTMLElement;

type Status = Record<string, unknown>;
const report = (status: Status, version = "1.0.0") => ({ version, status });
const AVAILABLE = { state: "available", version: "1.1.0", notes: [], failed: null, waiting: null };
const NOTES = [
  { version: "1.1.0", items: ["feat: shiny button", "fix(ui): crash on open", "chore: bump deps", "untagged change"], published: "2026-12-01T00:00:00Z", latest: "1.1.2" },
  { version: "1.0.0", items: ["feat!: new start"] },
];

// Renders the version line with update_status answering `status` and health answering `health`.
async function versionLine(status: Status, health: Handler = () => []) {
  backend({ update_status: () => report(status), health, ...handlers });
  const view = render(<Updates />);
  await screen.findByRole("button", { name: "About Harness 1.0.0" });
  return view;
}

// ---------------------------------------------------------------------------------------------------------------------
// Updates

test("shows nothing until the first update report arrives", () => {
  backend({});
  const { container } = render(<Updates />);
  expect(container.innerHTML).toBe("");
  expect(calls("update_status")).toHaveLength(1);
});

test("up to date: the version, no upgrade button, and the state read out only", async () => {
  await versionLine({ state: "up_to_date" });
  expect(status().textContent).toBe("Up to date");
  expect(status().className).toBe("sr-only");
  expect(document.querySelector(".version")!.getAttribute("aria-busy")).toBe("false");
  expect(button("About Harness 1.0.0").className).toBe("about-open");
  expect(button("About Harness 1.0.0").textContent).toBe("Harness 1.0.0");
  expect(document.querySelector(".update-restart")).toBeNull();
});

test.each(["dev", "unchecked"])("%s: the status says nothing", async (state) => {
  await versionLine({ state });
  expect(status().textContent).toBe("");
  expect(document.querySelector(".update-restart")).toBeNull();
});

test("available on the Mac: an upgrade button with the new version", async () => {
  await versionLine(AVAILABLE);
  expect(status().textContent).toBe("Version 1.1.0 is available");
  const b = button("Update to 1.1.0 and restart");
  expect(b.textContent).toBe("↑ 1.1.0");
  expect(b.disabled).toBe(false);
  expect(b.getAttribute("style")).toBeNull();
  expect(b.getAttribute("aria-describedby")).toBeNull();
  expect(popover()).toBeNull();
  expect(screen.queryByRole("button", { name: /What's new/ })).toBeNull();
});

test("available on the phone: the button and status name the Mac", async () => {
  env.remote = true;
  await versionLine(AVAILABLE);
  expect(status().textContent).toBe("Version 1.1.0 is available for your Mac");
  expect(button("Update Harness on your Mac to 1.1.0 and restart")).toBeTruthy();
});

test("a failed upgrade shows its reason on the version line", async () => {
  await versionLine({ ...AVAILABLE, failed: "disk full" });
  expect(status().textContent).toBe("Could not update: disk full");
  expect(status().className).toBe("update-failed");
});

test("an upgrade whose download is not uploaded yet says so on the version line, not as a failure", async () => {
  await versionLine({ ...AVAILABLE, waiting: "The download of version 1.1.0 for this Mac is not ready yet. Try again in a minute." });
  expect(status().textContent).toBe("The download of version 1.1.0 for this Mac is not ready yet. Try again in a minute.");
  expect(status().className).toBe("update-waiting");
  expect(button("Update to 1.1.0 and restart").disabled).toBe(false);
});

test("updating: the button fills with the download's progress and the line is busy", async () => {
  await versionLine({ state: "updating", version: "1.1.0", downloaded: 25, size: 100 });
  expect(status().textContent).toBe("Downloading 1.1.0…");
  expect(document.querySelector(".version")!.getAttribute("aria-busy")).toBe("true");
  expect(button(/About Harness/).className).toBe("about-open busy");
  const b = document.querySelector(".update-restart") as HTMLButtonElement;
  expect(b.textContent).toBe("Downloading…");
  expect(b.disabled).toBe(true);
  expect(b.getAttribute("aria-label")).toBeNull();
  expect(b.style.getPropertyValue("--progress")).toBe("25%");
});

test("updating: the fill stops at 100% when more than the listed size arrives", async () => {
  await versionLine({ state: "updating", version: "1.1.0", downloaded: 300, size: 100 });
  expect((document.querySelector(".update-restart") as HTMLElement).style.getPropertyValue("--progress")).toBe("100%");
});

test.each([null, 0])("updating with size %s: the button has no fill", async (size) => {
  await versionLine({ state: "updating", version: "1.1.0", downloaded: 5, size });
  expect(document.querySelector(".update-restart")!.getAttribute("style")).toBeNull();
});

test("restarting: the button and status say so", async () => {
  await versionLine({ state: "restarting", version: "1.1.0" });
  expect(status().textContent).toBe("Restarting into 1.1.0…");
  expect(document.querySelector(".update-restart")!.textContent).toBe("Restarting…");
  expect(document.querySelector(".version")!.getAttribute("aria-busy")).toBe("true");
});

test("polls every 2 seconds, every half second while downloading, and not while hidden", async () => {
  vi.useFakeTimers({ toFake: ["setInterval", "clearInterval"] });
  let s: Status = { state: "up_to_date" };
  backend({ update_status: () => report(s), health: () => [] });
  const { unmount } = render(<Updates />);
  await screen.findByText("Up to date");
  expect(calls("update_status")).toHaveLength(1);
  await act(async () => vi.advanceTimersByTime(1999));
  expect(calls("update_status")).toHaveLength(1);
  s = { state: "updating", version: "1.1.0", downloaded: 0, size: null };
  await act(async () => vi.advanceTimersByTime(1));
  await screen.findByText("Downloading 1.1.0…");
  // The interval restarts at the faster rate, with one load straight away.
  expect(calls("update_status")).toHaveLength(3);
  await act(async () => vi.advanceTimersByTime(500));
  expect(calls("update_status")).toHaveLength(4);
  hidden = true;
  await act(async () => vi.advanceTimersByTime(500));
  expect(calls("update_status")).toHaveLength(4);
  unmount();
  hidden = false;
  await act(async () => vi.advanceTimersByTime(5000));
  expect(calls("update_status")).toHaveLength(4);
});

test("a failed poll keeps the last report", async () => {
  let ok = true;
  vi.useFakeTimers({ toFake: ["setInterval", "clearInterval"] });
  backend({ update_status: () => (ok ? report({ state: "up_to_date" }) : fail("offline")()), health: () => [] });
  render(<Updates />);
  await screen.findByText("Up to date");
  ok = false;
  await act(async () => vi.advanceTimersByTime(2000));
  expect(calls("update_status")).toHaveLength(2);
  expect(status().textContent).toBe("Up to date");
});

test("a newer version replaces the upgrade button, starting it afresh", async () => {
  vi.useFakeTimers({ toFake: ["setInterval", "clearInterval"] });
  let s: Status = { ...AVAILABLE, notes: NOTES };
  backend({ update_status: () => report(s), health: () => [], restart_to_update: () => new Promise(() => {}) });
  render(<Updates />);
  fireEvent.click(await screen.findByRole("button", { name: "Update to 1.1.0 and restart" }));
  expect(document.querySelector(".update-restart")!.textContent).toBe("Downloading…");
  s = { ...AVAILABLE, version: "1.2.0" };
  await act(async () => vi.advanceTimersByTime(2000));
  expect(button("Update to 1.2.0 and restart").disabled).toBe(false);
});

// ---------------------------------------------------------------------------------------------------------------------
// RestartToUpdate

test("a click starts the upgrade and the button waits", async () => {
  const run = later();
  backend({ restart_to_update: () => run.promise });
  await versionLine({ ...AVAILABLE, notes: NOTES });
  fireEvent.click(button("Update to 1.1.0 and restart"));
  expect(calls("restart_to_update")).toEqual([["restart_to_update"]]);
  const b = document.querySelector(".update-restart") as HTMLButtonElement;
  expect(b.textContent).toBe("Downloading…");
  expect(b.disabled).toBe(true);
  expect(b.getAttribute("aria-describedby")).toBeNull();
  expect(popover()).toBeNull();
});

test("on the Mac, a failed upgrade frees the button again", async () => {
  backend({ restart_to_update: fail("no") });
  await versionLine(AVAILABLE);
  fireEvent.click(button("Update to 1.1.0 and restart"));
  await waitFor(() => expect(button("Update to 1.1.0 and restart").disabled).toBe(false));
  expect(checkConnection).not.toHaveBeenCalled();
});

test("on the phone, a failed upgrade frees the button when the Mac still answers", async () => {
  env.remote = true;
  backend({ restart_to_update: fail("no") });
  await versionLine(AVAILABLE);
  fireEvent.click(button(/^Update Harness on your Mac/));
  await waitFor(() => expect(button(/^Update Harness on your Mac/).disabled).toBe(false));
  expect(checkConnection).toHaveBeenCalledWith("update button");
});

test("on the phone, the button keeps waiting when the Mac went away during the upgrade", async () => {
  env.remote = true;
  env.reachable = false;
  backend({ restart_to_update: fail("no") });
  await versionLine(AVAILABLE);
  fireEvent.click(button(/^Update Harness on your Mac/));
  await waitFor(() => expect(checkConnection).toHaveBeenCalledWith("update button"));
  await act(async () => {});
  expect((document.querySelector(".update-restart") as HTMLButtonElement).disabled).toBe(true);
});

test("the notes describe the button, and list features, fixes and chores, but not untagged titles", async () => {
  await versionLine({ ...AVAILABLE, notes: NOTES });
  const b = button("Update to 1.1.0 and restart");
  expect(b.getAttribute("aria-describedby")).toBe("whats-new");
  expect(popover().hidden).toBe(true);
  expect(popover().getAttribute("aria-label")).toBe("What's new in 1.1.0");
  const items = [...popover().querySelectorAll("li")].map((li) => [li.className, li.textContent]);
  expect(items).toEqual([
    ["whats-new-item whats-new-feature", "Featureshiny button"],
    ["whats-new-item whats-new-bug", "Bug fixcrash on open"],
    ["whats-new-item whats-new-chore", "Chorebump deps"],
    ["whats-new-item whats-new-feature", "Featurenew start"],
  ]);
  const headings = [...popover().querySelectorAll("h3")].map((h) => h.textContent);
  expect(headings).toEqual([
    `Version 1.1.0 · ${new Date("2026-12-01T00:00:00Z").toLocaleDateString()} · Release notes on GitHub`,
    "Version 1.0.0 · Release notes on GitHub",
  ]);
  const links = [...popover().querySelectorAll("a")].map((a) => a.getAttribute("href"));
  expect(links).toEqual([
    "https://github.com/codeallthethingz/harness-harness/releases/tag/v1.1.2",
    "https://github.com/codeallthethingz/harness-harness/releases/tag/v1.0.0",
  ]);
});

test("a release notes link opens in the browser", async () => {
  backend({ open_url: () => undefined });
  await versionLine({ ...AVAILABLE, notes: NOTES });
  const link = popover().querySelector("a")!;
  expect(fireEvent.click(link)).toBe(false);
  expect(calls("open_url")).toEqual([["open_url", { url: "https://github.com/codeallthethingz/harness-harness/releases/tag/v1.1.2" }]]);
});

test("a link that fails to open is ignored", async () => {
  backend({ open_url: fail("no browser") });
  await versionLine({ ...AVAILABLE, notes: NOTES });
  fireEvent.click(popover().querySelector("a")!);
  await act(async () => {});
  expect(calls("open_url")).toHaveLength(1);
});

test("the notes open while a mouse hovers, not on a touch", async () => {
  await versionLine({ ...AVAILABLE, notes: NOTES });
  const box = button(/^Update/).parentElement!;
  fireEvent.pointerEnter(box, { pointerType: "touch" });
  expect(popover().hidden).toBe(true);
  fireEvent.pointerEnter(box, { pointerType: "mouse" });
  expect(popover().hidden).toBe(false);
  fireEvent.pointerLeave(box, { pointerType: "touch" });
  expect(popover().hidden).toBe(false);
  fireEvent.pointerLeave(box, { pointerType: "mouse" });
  expect(popover().hidden).toBe(true);
});

test("Escape anywhere closes the notes; other keys do not", async () => {
  await versionLine({ ...AVAILABLE, notes: NOTES });
  fireEvent.pointerEnter(button(/^Update/).parentElement!, { pointerType: "mouse" });
  fireEvent.keyDown(document, { key: "Enter" });
  expect(popover().hidden).toBe(false);
  fireEvent.keyDown(document, { key: "Escape" });
  expect(popover().hidden).toBe(true);
});

test("Escape inside the button's box closes the notes and is kept from the drawer", async () => {
  await versionLine({ ...AVAILABLE, notes: NOTES });
  const b = button(/^Update/);
  // Closed: Escape passes on.
  expect(fireEvent.keyDown(b, { key: "Escape" })).toBe(true);
  fireEvent.pointerEnter(b.parentElement!, { pointerType: "mouse" });
  expect(fireEvent.keyDown(b, { key: "Enter" })).toBe(true);
  expect(popover().hidden).toBe(false);
  expect(fireEvent.keyDown(b, { key: "Escape" })).toBe(false);
  expect(popover().hidden).toBe(true);
});

test("Escape on an open box with no notes passes on", async () => {
  await versionLine(AVAILABLE);
  const b = button(/^Update/);
  fireEvent.pointerEnter(b.parentElement!, { pointerType: "mouse" });
  expect(fireEvent.keyDown(b, { key: "Escape" })).toBe(true);
});

test("a press outside closes the notes; one inside does not", async () => {
  await versionLine({ ...AVAILABLE, notes: NOTES });
  fireEvent.pointerEnter(button(/^Update/).parentElement!, { pointerType: "mouse" });
  fireEvent.pointerDown(popover());
  expect(popover().hidden).toBe(false);
  fireEvent.pointerDown(document.body);
  expect(popover().hidden).toBe(true);
});

test("the document listeners go once the notes close", async () => {
  const remove = vi.spyOn(document, "removeEventListener");
  await versionLine({ ...AVAILABLE, notes: NOTES });
  fireEvent.pointerEnter(button(/^Update/).parentElement!, { pointerType: "mouse" });
  expect(remove.mock.calls.filter(([t]) => t === "keydown" || t === "pointerdown")).toHaveLength(0);
  fireEvent.pointerLeave(button(/^Update/).parentElement!, { pointerType: "mouse" });
  expect(remove.mock.calls.filter(([t]) => t === "keydown" || t === "pointerdown").map(([t]) => t)).toEqual(["keydown", "pointerdown"]);
});

test("keyboard focus opens the notes; a click's focus does not", async () => {
  await versionLine({ ...AVAILABLE, notes: NOTES });
  const b = button(/^Update/);
  vi.spyOn(b, "matches").mockReturnValue(false);
  fireEvent.focus(b);
  expect(popover().hidden).toBe(true);
  vi.mocked(b.matches).mockImplementation((s) => s === ":focus-visible");
  fireEvent.focus(b);
  expect(popover().hidden).toBe(false);
});

test("focus moving inside the box keeps the notes open; leaving it closes them", async () => {
  await versionLine({ ...AVAILABLE, notes: NOTES });
  const b = button(/^Update/);
  fireEvent.pointerEnter(b.parentElement!, { pointerType: "mouse" });
  fireEvent.blur(b, { relatedTarget: popover() });
  expect(popover().hidden).toBe(false);
  fireEvent.blur(b, { relatedTarget: document.body });
  expect(popover().hidden).toBe(true);
});

test("on the phone, a ? button beside the upgrade button toggles the notes", async () => {
  env.remote = true;
  await versionLine({ ...AVAILABLE, notes: NOTES });
  const q = button("What's new in 1.1.0");
  expect(q.textContent).toBe("?");
  expect(q.getAttribute("aria-controls")).toBe("whats-new");
  expect(q.getAttribute("aria-expanded")).toBe("false");
  fireEvent.click(q);
  expect(q.getAttribute("aria-expanded")).toBe("true");
  expect(popover().hidden).toBe(false);
  fireEvent.click(q);
  expect(popover().hidden).toBe(true);
});

test("on the phone, there is no ? button without notes", async () => {
  env.remote = true;
  await versionLine(AVAILABLE);
  expect(screen.queryByRole("button", { name: /What's new/ })).toBeNull();
});

// ---------------------------------------------------------------------------------------------------------------------
// StatusOrb and StatusDialog

const orb = () => document.querySelector(".orb") as HTMLElement;
const statusButton = () => document.querySelector(".status-open") as HTMLButtonElement;

test("the orb says checking until health answers", async () => {
  await versionLine({ state: "up_to_date" }, () => new Promise(() => {}));
  expect(statusButton().getAttribute("aria-label")).toBe("Status: checking");
  expect(statusButton().title).toBe("Status: checking");
  expect(orb().className).toBe("orb unknown");
  expect(statusButton().textContent).toBe("");
  fireEvent.click(statusButton());
  expect(screen.getByText("Checking…")).toBeTruthy();
});

test("no warnings: a green orb and an all-clear dialog", async () => {
  await versionLine({ state: "up_to_date" });
  await waitFor(() => expect(statusButton().getAttribute("aria-label")).toBe("Status: all good"));
  expect(orb().className).toBe("orb");
  expect(statusButton().textContent).toBe("");
  fireEvent.click(statusButton());
  expect(screen.getByText("Everything is fine: no problems found.")).toBeTruthy();
});

test("one warning: a flashing orb with its count, and the warning in the dialog", async () => {
  await versionLine({ state: "up_to_date" }, () => [{ title: "Disk", description: "Almost full.", resets_at: null }]);
  await waitFor(() => expect(statusButton().getAttribute("aria-label")).toBe("Status: 1 warning"));
  expect(orb().className).toBe("orb warning");
  expect(statusButton().textContent).toBe("1");
  fireEvent.click(statusButton());
  expect(screen.getByRole("heading", { name: "Disk" })).toBeTruthy();
  expect(screen.getByText("Almost full.").textContent).toBe("Almost full.");
});

test("two warnings: the label is plural and a reset time is given", async () => {
  const resets = 1_800_000_000;
  await versionLine({ state: "up_to_date" }, () => [
    { title: "Disk", description: "Almost full.", resets_at: null },
    { title: "Limit", description: "Weekly limit reached.", resets_at: resets },
  ]);
  await waitFor(() => expect(statusButton().getAttribute("aria-label")).toBe("Status: 2 warnings"));
  expect(statusButton().textContent).toBe("2");
  fireEvent.click(statusButton());
  const when = new Date(resets * 1000).toLocaleString([], { weekday: "long", hour: "2-digit", minute: "2-digit" });
  expect(screen.getByText(/Weekly limit/).textContent).toBe(`Weekly limit reached. It resets ${when}.`);
});

test("a failed check: a grey orb and the reason in the dialog", async () => {
  await versionLine({ state: "up_to_date" }, fail("no route"));
  await waitFor(() => expect(statusButton().getAttribute("aria-label")).toBe("Status: could not be checked"));
  expect(orb().className).toBe("orb unknown");
  fireEvent.click(statusButton());
  expect(screen.getByText("Could not check the Mac: no route")).toBeTruthy();
});

test("the status dialog closes and gives focus back", async () => {
  await versionLine({ state: "up_to_date" });
  statusButton().focus();
  fireEvent.click(statusButton());
  expect((document.querySelector("dialog") as HTMLDialogElement).open).toBe(true);
  fireEvent.click(button("Close"));
  expect(document.querySelector("dialog")).toBeNull();
  expect(document.activeElement).toBe(statusButton());
});

test("health is polled every 30 seconds, not while hidden, and not after unmount", async () => {
  vi.useFakeTimers({ toFake: ["setInterval", "clearInterval"] });
  const { unmount } = await versionLine({ state: "up_to_date" });
  await waitFor(() => expect(calls("health")).toHaveLength(1));
  await act(async () => vi.advanceTimersByTime(29_999));
  expect(calls("health")).toHaveLength(1);
  await act(async () => vi.advanceTimersByTime(1));
  expect(calls("health")).toHaveLength(2);
  hidden = true;
  await act(async () => vi.advanceTimersByTime(30_000));
  expect(calls("health")).toHaveLength(2);
  hidden = false;
  unmount();
  await act(async () => vi.advanceTimersByTime(30_000));
  expect(calls("health")).toHaveLength(2);
});

// ---------------------------------------------------------------------------------------------------------------------
// AboutDialog

const about = () => document.querySelector("dialog.about") as HTMLDialogElement;
async function openAbout(status: Status = { state: "up_to_date" }) {
  await versionLine(status);
  const opener = button("About Harness 1.0.0");
  opener.focus();
  fireEvent.click(opener);
  return opener;
}

test("opens modal with Close focused, and loads the release history", async () => {
  backend({ release_history: () => new Promise(() => {}) });
  await openAbout();
  expect(about().open).toBe(true);
  expect(document.activeElement).toBe(button("Close"));
  expect(screen.getByRole("heading", { level: 2 }).textContent).toBe("Harness 1.0.0");
  expect(screen.getByText("Loading release notes…")).toBeTruthy();
  expect(calls("release_history")).toEqual([["release_history"]]);
});

test("the GitHub link opens the repository in the browser", async () => {
  backend({ release_history: () => new Promise(() => {}), open_url: () => undefined });
  await openAbout();
  fireEvent.click(screen.getByRole("link", { name: "Harness on GitHub" }));
  expect(calls("open_url")).toEqual([["open_url", { url: "https://github.com/codeallthethingz/harness-harness" }]]);
});

test("a failed load says why", async () => {
  backend({ release_history: fail("rate limited") });
  await openAbout();
  expect(await screen.findByText("Could not load the release notes: rate limited")).toBeTruthy();
});

test("releases with no items are left out, which can leave none", async () => {
  backend({ release_history: () => ({ seen: null, notes: [{ version: "0.3.0", items: [] }] }) });
  await openAbout();
  expect(await screen.findByText("No release notes yet.")).toBeTruthy();
  expect(screen.queryByText("New since you last looked")).toBeNull();
});

test("lists each release with features, then fixes, then chores, and flags breaking changes", async () => {
  const items = ["chore: tidy", "fix: crash", "feat: thing", "no prefix here"];
  backend({
    release_history: () => ({
      seen: null,
      notes: [
        { version: "1.0.0", items },
        { version: "0.9.0", items: ["feat(api)!: renamed"] },
        { version: "0.8.0", items: ["fix: x", "docs: BREAKING CHANGE noted"] },
      ],
    }),
  });
  await openAbout();
  const row = await screen.findByRole("region", { name: "Version 1.0.*" });
  expect([...row.querySelectorAll("li")].map((li) => li.textContent)).toEqual(["Featurething", "Bug fixcrash", "Choretidy"]);
  expect(row.querySelector(".release-versions")!.textContent).toBe("1.0.*");
  const breaking = (v: string) => screen.getByRole("region", { name: `Version ${v}` }).querySelectorAll(".release-versions a");
  expect([...breaking("0.9.*")].map((a) => [a.textContent, a.getAttribute("href")])).toEqual([
    ["0.9.*", "https://github.com/codeallthethingz/harness-harness/releases/tag/v0.9.0"],
    ["Breaking changes", "https://github.com/codeallthethingz/harness-harness/releases/tag/v0.9.0"],
  ]);
  expect(breaking("0.8.*")).toHaveLength(2);
});

test("patch releases of one minor version make one X.Y.* row with all their items, linked to the newest patch", async () => {
  backend({
    release_history: () => ({
      seen: null,
      notes: [
        { version: "0.123.2", items: ["fix: second"] },
        { version: "0.123.1", items: ["feat: first", "chore!: gone"] },
        { version: "0.122.0", items: ["feat: older"] },
      ],
    }),
  });
  await openAbout();
  await screen.findByRole("region", { name: "Version 0.123.*" });
  const rows = [...about().querySelectorAll("section.release-row")];
  expect(rows.map((s) => s.getAttribute("aria-label"))).toEqual(["Version 0.123.*", "Version 0.122.*"]);
  const row = rows[0];
  expect([...row.querySelectorAll("li")].map((li) => li.textContent)).toEqual(["Featurefirst", "Bug fixsecond", "Choregone"]);
  const tag = "https://github.com/codeallthethingz/harness-harness/releases/tag/v0.123.2";
  expect([...row.querySelectorAll(".release-versions a")].map((a) => [a.textContent, a.getAttribute("href")])).toEqual([
    ["0.123.*", tag],
    ["Breaking changes", tag],
  ]);
});

test("releases since the last one seen are gathered above, and left out below", async () => {
  backend({
    release_history: () => ({
      seen: "0.8.0",
      notes: [
        { version: "1.1.0", items: ["feat: future"] },
        { version: "1.0.0", items: ["feat: now"] },
        { version: "0.9.0", items: ["fix: between"] },
        { version: "0.8.0", items: ["fix: seen"] },
      ],
    }),
  });
  await openAbout();
  const since = await screen.findByRole("region", { name: "New since you last looked" });
  expect(since.querySelector(".release-versions")!.textContent).toBe("1.0.0skipped 0.9.0");
  expect([...since.querySelectorAll("li")].map((li) => li.textContent)).toEqual(["Featurenow", "Bug fixbetween"]);
  const below = [...about().querySelectorAll("section.release-row")].map((s) => s.getAttribute("aria-label"));
  expect(below).toEqual(["Version 1.1.*", "Version 0.8.*"]);
});

test("more than one skipped release is listed with commas", async () => {
  backend({
    release_history: () => ({
      seen: "0.7.0",
      notes: [
        { version: "1.0.0", items: ["feat: now"] },
        { version: "0.9.0", items: ["fix: a"] },
        { version: "0.8.0", items: ["fix: b"] },
      ],
    }),
  });
  await openAbout();
  const since = await screen.findByRole("region", { name: "New since you last looked" });
  expect(since.querySelector(".release-versions")!.textContent).toBe("1.0.0skipped 0.9.0, 0.8.0");
  expect(screen.getByText("No release notes yet.")).toBeTruthy();
});

test("a seen version with only the running release lists no skipped ones", async () => {
  backend({ release_history: () => ({ seen: "0.9", notes: [{ version: "1.0.0", items: ["feat: now"] }] }) });
  await openAbout();
  const since = await screen.findByRole("region", { name: "New since you last looked" });
  expect(since.querySelector(".release-versions")!.textContent).toBe("1.0.0");
});

test("Close closes the dialog and gives focus back to the version", async () => {
  backend({ release_history: () => new Promise(() => {}) });
  const opener = await openAbout();
  fireEvent.click(button("Close"));
  expect(about()).toBeNull();
  expect(document.activeElement).toBe(opener);
});

test("Restart restarts Harness and waits", async () => {
  backend({ release_history: () => new Promise(() => {}), restart_app: () => new Promise(() => {}) });
  await openAbout();
  const restart = button("Restart Harness");
  expect(restart.disabled).toBe(false);
  fireEvent.click(restart);
  expect(calls("restart_app")).toEqual([["restart_app"]]);
  expect(restart.textContent).toBe("Restarting…");
  expect(restart.disabled).toBe(true);
});

test("on the Mac, a failed restart says why and frees the button", async () => {
  let n = 0;
  backend({ release_history: () => new Promise(() => {}), restart_app: () => (n++ ? new Promise(() => {}) : fail("denied")()) });
  await openAbout();
  fireEvent.click(button("Restart Harness"));
  expect(await screen.findByText("Could not restart: denied")).toBeTruthy();
  expect(button("Restart Harness").textContent).toBe("Restart");
  expect(button("Restart Harness").disabled).toBe(false);
  expect(checkConnection).not.toHaveBeenCalled();
  // A second try clears the old error.
  fireEvent.click(button("Restart Harness"));
  expect(screen.queryByText(/Could not restart/)).toBeNull();
});

test("on the phone, a failed restart says why when the Mac still answers", async () => {
  env.remote = true;
  backend({ release_history: () => new Promise(() => {}), restart_app: fail("denied") });
  await openAbout();
  fireEvent.click(button("Restart Harness on your Mac"));
  expect(await screen.findByText("Could not restart: denied")).toBeTruthy();
  expect(checkConnection).toHaveBeenCalledWith("restart button");
});

test("on the phone, Restart keeps waiting when the Mac went away", async () => {
  env.remote = true;
  env.reachable = false;
  backend({ release_history: () => new Promise(() => {}), restart_app: fail("cut off") });
  await openAbout();
  fireEvent.click(button("Restart Harness on your Mac"));
  await waitFor(() => expect(checkConnection).toHaveBeenCalledWith("restart button"));
  await act(async () => {});
  expect(screen.queryByText(/Could not restart/)).toBeNull();
  expect(button("Restart Harness on your Mac").textContent).toBe("Restarting…");
});

test("Restart is off while an update is under way", async () => {
  backend({ release_history: () => new Promise(() => {}) });
  await openAbout({ state: "updating", version: "1.1.0", downloaded: 0, size: null });
  expect(button("Restart Harness").disabled).toBe(true);
});
