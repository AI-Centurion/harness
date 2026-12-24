import { act, fireEvent, screen, waitFor } from "@testing-library/react";
import { beforeEach, expect, test, vi } from "vitest";
import { calls, fail, setHidden, button, versionLine } from "./about.helpers";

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
  await versionLine({ state: "up_to_date" }, () => [{ title: "Disk", description: "Almost full.", resets_at: null, memory_users: [] }]);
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
    { title: "Disk", description: "Almost full.", resets_at: null, memory_users: [] },
    { title: "Limit", description: "Weekly limit reached.", resets_at: resets, memory_users: [] },
  ]);
  await waitFor(() => expect(statusButton().getAttribute("aria-label")).toBe("Status: 2 warnings"));
  expect(statusButton().textContent).toBe("2");
  fireEvent.click(statusButton());
  const when = new Date(resets * 1000).toLocaleString([], { weekday: "long", hour: "2-digit", minute: "2-digit" });
  expect(screen.getByText(/Weekly limit/).textContent).toBe(`Weekly limit reached. It resets ${when}.`);
});

test("the memory warning lists what uses the memory, and goes when health no longer reports it", async () => {
  vi.useFakeTimers({ toFake: ["setInterval", "clearInterval"] });
  const memory_users = [
    { name: "Brave Browser", bytes: 3.44 * 1024 ** 3 },
    { name: "Harness workers", bytes: 1024 ** 3 },
    { name: "Slack", bytes: 453.2 * 1024 ** 2 },
  ];
  let warnings = [{ title: "The Mac is short of memory", description: "New workers wait.", resets_at: null, memory_users }];
  await versionLine({ state: "up_to_date" }, () => warnings);
  await waitFor(() => expect(statusButton().getAttribute("aria-label")).toBe("Status: 1 warning"));
  fireEvent.click(statusButton());
  const list = screen.getByRole("list", { name: "Largest users of memory" });
  expect([...list.children].map((row) => [...row.children].map((cell) => cell.textContent))).toEqual([
    ["Brave Browser", "3.4 GB"],
    ["Harness workers", "1.0 GB"],
    ["Slack", "453 MB"],
  ]);
  warnings = [];
  await act(async () => vi.advanceTimersByTime(30_000));
  expect(statusButton().getAttribute("aria-label")).toBe("Status: all good");
  expect(screen.queryByRole("list", { name: "Largest users of memory" })).toBeNull();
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
  setHidden(true);
  await act(async () => vi.advanceTimersByTime(30_000));
  expect(calls("health")).toHaveLength(2);
  setHidden(false);
  unmount();
  await act(async () => vi.advanceTimersByTime(30_000));
  expect(calls("health")).toHaveLength(2);
});
