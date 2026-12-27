import { act, fireEvent, render, screen } from "@testing-library/react";
import { expect, test, vi } from "vitest";
import { backend, panel } from "./SessionPanel.helpers";
import { Group } from "./Group";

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
