import { act, fireEvent, render, screen } from "@testing-library/react";
import { expect, test, vi } from "vitest";
import { backend, panel } from "./SessionPanel.helpers";
import { Group } from "./Group";
import { statesOnScreen } from "../follow/screenStates";

type GroupProps = Parameters<typeof Group>[0];
let n = 0;
// A Group of its own project, so folding one test's group leaves the next test's open.
const group = (over: Partial<GroupProps> = {}) =>
  render(
    <Group project={`g${++n}`} text="Things" icon={<svg className="icon" />} fetches={0} busy={false} count={undefined} {...over}>
      <p>inside</p>
    </Group>,
  );
const head = () => screen.getByRole("button", { name: "Things", expanded: true });
const shut = () => screen.findByRole("button", { name: /^Things/, expanded: false });

test("open, the heading shows its words, the waiting count, the warning and the action, then the contents", () => {
  backend();
  group({ waiting: { count: 2, label: "2 waiting" }, warning: <b>warn</b>, action: <button>Add</button> });
  const heading = head().closest("h3")!;
  expect(heading.textContent).toBe("Things2warnAdd");
  expect(screen.getByRole("img", { name: "2 waiting" }).textContent).toBe("2");
  expect(screen.getByText("inside")).toBeTruthy();
});

test("a waiting count of 0 shows nothing", () => {
  backend();
  group({ waiting: { count: 0, label: "none waiting" } });
  expect(screen.queryByRole("img", { name: "none waiting" })).toBeNull();
});

test("folded, the button names what it hides and what waits, keeps the warning beside it, and unfolds on a click", async () => {
  backend();
  group({ count: 3, dot: "asking", waiting: { count: 2, label: "2 waiting" }, warning: <b>warn</b> });
  fireEvent.click(head());
  const button = await shut();
  expect(button.getAttribute("aria-label")).toBe("Things, 3 hidden, 2 waiting, something here is waiting for you");
  expect(button.textContent).toBe("32");
  expect(screen.getByText("warn").parentElement!.className).toBe("shut-warning");
  expect(screen.queryByText("inside")).toBeNull();
  fireEvent.click(button);
  expect(await screen.findByText("inside")).toBeTruthy();
});

test("folded with an unread dot and no count, it says something changed", async () => {
  backend();
  group({ dot: "unread" });
  fireEvent.click(head());
  const button = await shut();
  expect(button.getAttribute("aria-label")).toBe("Things, something here changed");
  expect(button.querySelector("span[aria-hidden]")).toBeTruthy();
  expect(document.querySelector(".shut-warning")).toBeNull();
});

test("folded with nothing to count, it shows only its icon", async () => {
  backend();
  group();
  fireEvent.click(head());
  const button = await shut();
  expect(button.getAttribute("aria-label")).toBe("Things");
  expect(button.querySelector("span")).toBeNull();
});

test("a fetch still running 2 s after the heading's wave shows a spinner on the heading", async () => {
  backend({ pull_requests: () => new Promise(() => {}) });
  vi.useFakeTimers({ shouldAdvanceTime: true });
  try {
    panel();
    await act(async () => {
      await vi.advanceTimersByTimeAsync(2000);
    });
    expect(screen.queryByRole("status", { name: "Loading pull requests" })).toBeNull();
    await act(async () => {
      await vi.advanceTimersByTimeAsync(1000);
    });
    expect(screen.getByRole("status", { name: "Loading pull requests" })).toBeTruthy();
  } finally {
    vi.useRealTimers();
  }
});

test("a waiting count of 1 shows", () => {
  backend();
  group({ waiting: { count: 1, label: "1 waiting" } });
  expect(screen.getByRole("img", { name: "1 waiting" }).textContent).toBe("1");
});

test("each letter of the heading's wave starts 25 ms after the one before", () => {
  backend();
  group();
  const delays = [...head().querySelectorAll(".wave span")].map((s) => (s as HTMLElement).style.animationDelay);
  expect(delays).toEqual(["0ms", "25ms", "50ms", "75ms", "100ms", "125ms"]);
});

test("whether the group is folded is published to followers of the owner only", () => {
  backend();
  group();
  expect(statesOnScreen().get(`fold:g${n}/Things`)).toEqual({ value: { value: false }, project: "" });
});

test("a busy fetch shows the spinner 2 s after the whole wave of the heading's letters, and never on the first render", async () => {
  backend();
  // A spinner shown on the first render would be taken away right after it: React adds the heading in one piece.
  const removed: string[] = [];
  const note = (records: MutationRecord[]) => records.forEach((r) => r.removedNodes.forEach((node) => removed.push((node as Element).className)));
  const observer = new MutationObserver(note);
  observer.observe(document.body, { childList: true, subtree: true });
  vi.useFakeTimers();
  try {
    group({ busy: true });
    note(observer.takeRecords());
    expect(removed).toEqual([]);
    // The wave of "Things": 300 ms for each letter, the last starting 5 × 25 ms after the first.
    await act(async () => {
      await vi.advanceTimersByTimeAsync(2424);
    });
    expect(screen.queryByRole("status", { name: "Loading things" })).toBeNull();
    await act(async () => {
      await vi.advanceTimersByTimeAsync(1);
    });
    expect(screen.getByRole("status", { name: "Loading things" })).toBeTruthy();
  } finally {
    observer.disconnect();
    vi.useRealTimers();
  }
});

test("a group that is not busy shows no spinner", async () => {
  backend();
  vi.useFakeTimers();
  try {
    group();
    await act(async () => {
      await vi.advanceTimersByTimeAsync(5000);
    });
    expect(screen.queryByRole("status", { name: "Loading things" })).toBeNull();
  } finally {
    vi.useRealTimers();
  }
});
