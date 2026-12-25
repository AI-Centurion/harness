import { expect, test, vi } from "vitest";
import { fireEvent, render, screen } from "@testing-library/react";
import { BusyWorkers } from "./BusyWorkers";

type Busy = Parameters<typeof BusyWorkers>[0]["busy"];
const worker = (over: Partial<Busy[number]> = {}): Busy[number] => ({ name: "Fix the header", text: "", item: 7, working: true, ...over });

test.each([
  [{ number: 2, agentName: "odd-yak", onGitHub: true }, "Agent 2, odd-yak on GitHub"],
  [{ number: 2, agentName: "odd-yak", onGitHub: false }, "Agent 2, odd-yak"],
  [{ number: 0 }, "Agent 0"],
  [{ agentName: "odd-yak" }, "Agent, odd-yak"],
  [{ agentName: null, onGitHub: true }, "Agent on GitHub"],
  [{}, "Agent"],
])("%o is named %s", (over, name) => {
  render(<BusyWorkers busy={[worker(over)]} onWorker={() => {}} />);
  const button = screen.getByRole("button");
  expect(button.getAttribute("aria-label")).toBe(`Open the log of ${name}`);
  expect(button.textContent).toBe(` ${name}`);
  expect(button.getAttribute("title")).toBe("Fix the header");
});

test("pressing an agent opens its item's log", () => {
  const onWorker = vi.fn();
  render(<BusyWorkers busy={[worker({ item: 3 }), worker({ item: 9, number: 4 })]} onWorker={onWorker} />);
  fireEvent.click(screen.getByRole("button", { name: "Open the log of Agent 4" }));
  expect(onWorker).toHaveBeenCalledTimes(1);
  expect(onWorker).toHaveBeenCalledWith(9);
});

test("a working agent shows a spinner and its step", () => {
  const { container } = render(<BusyWorkers busy={[worker({ text: "Running tests" })]} onWorker={() => {}} />);
  const row = container.querySelector(".busy-row")!;
  expect(row.className).toBe("muted busy-row");
  expect(row.querySelector(".spinner")!.getAttribute("aria-hidden")).toBe("true");
  expect(row.querySelector(".hourglass")).toBeNull();
  expect(row.lastElementChild!.textContent).toBe("Running tests");
});

test("a working agent with no step says it is working", () => {
  const { container } = render(<BusyWorkers busy={[worker()]} onWorker={() => {}} />);
  expect(container.querySelector(".busy-row")!.lastElementChild!.textContent).toBe("working");
});

test("a waiting agent shows an hourglass and says it waits, whatever its step", () => {
  const { container } = render(<BusyWorkers busy={[worker({ working: false, text: "Running tests" })]} onWorker={() => {}} />);
  const row = container.querySelector(".busy-row")!;
  expect(row.querySelector(".spinner")).toBeNull();
  const hourglass = row.querySelector(".hourglass")!;
  expect(hourglass.getAttribute("aria-hidden")).toBe("true");
  expect(hourglass.textContent).toBe("⏳");
  expect(row.lastElementChild!.textContent).toBe("waiting");
});

test("one row for each agent", () => {
  const { container } = render(<BusyWorkers busy={[worker({ item: 1 }), worker({ item: 2 })]} onWorker={() => {}} />);
  expect(container.querySelectorAll(".busy-row")).toHaveLength(2);
});

test("no agents draw nothing", () => {
  const { container } = render(<BusyWorkers busy={[]} onWorker={() => {}} />);
  expect(container.innerHTML).toBe("");
});
