import { act, fireEvent, screen } from "@testing-library/react";
import { beforeEach, expect, test, vi } from "vitest";
import { backend, calls, fail, button, popover, AVAILABLE, NOTES, versionLine } from "./about.helpers";

// isRemote is read through a getter so each test can switch between the Mac and the phone.
const env = vi.hoisted(() => ({ remote: false, reachable: true }));

vi.mock("../transport", () => ({
  get isRemote() {
    return env.remote;
  },
  invoke: vi.fn(),
  poll: vi.fn(),
  checkConnection: vi.fn(async () => {}),
  connection: { reachable: () => env.reachable },
}));

beforeEach(() => {
  env.remote = false;
  env.reachable = true;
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
