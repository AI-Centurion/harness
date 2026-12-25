import { act, fireEvent, screen, waitFor } from "@testing-library/react";
import { expect, test, vi } from "vitest";
import { backend, button, prd, view } from "./DiffView.helpers";

const listed = () => [...document.querySelectorAll(".checks-list [aria-label]")].map((m) => m.getAttribute("aria-label"));

test("lists the check runs without skipped ones, timed from first start to last finish", async () => {
  backend({
    pull_request_diff: () =>
      prd({
        checks: {
          state: "passed",
          failing: [],
          runs: [
            { name: "build", state: "passed", step: "build", startedAt: "2026-01-01T10:00:00Z", completedAt: "2026-01-01T10:01:05Z" },
            { name: "lint", state: "failed", result: "cancelled", step: "lint", startedAt: "2026-01-01T10:00:30Z", completedAt: "2026-01-01T10:02:07Z" },
            { name: "deploy", state: "passed", result: "skipped", step: "deploy", startedAt: "2026-01-01T09:00:00Z", completedAt: "2026-01-01T12:00:00Z" },
            { name: "status", state: "passed", step: "status" },
          ],
        },
      }),
  });
  const { container } = view();
  await screen.findByRole("button", { name: "Merge" });
  expect(container.querySelector(".checks-timer")!.textContent).toBe("2:07");
  fireEvent.click(button(/2 of 3 checks passed, 1 cancelled/));
  expect(listed()).toEqual(["build: passed", "lint: cancelled", "status: passed"]);
});

test("times runs of an hour or more as hours, minutes and seconds", async () => {
  backend({
    pull_request_diff: () =>
      prd({ checks: { state: "passed", failing: [], runs: [{ name: "e2e", state: "passed", step: "e2e", startedAt: "2026-01-01T10:00:00Z", completedAt: "2026-01-01T11:02:03Z" }] } }),
  });
  const { container } = view();
  await screen.findByRole("button", { name: "Merge" });
  expect(container.querySelector(".checks-timer")!.textContent).toBe("1:02:03");
});

test("no timer before any run has started", async () => {
  backend({ pull_request_diff: () => prd({ checks: { state: "pending", failing: [], runs: [{ name: "queued", state: "passed", step: "queued" }] } }) });
  const { container } = view();
  await screen.findByRole("button", { name: "Merge" });
  expect(container.querySelector(".checks-timer")).toBeNull();
  expect(button(/1 check passed/)).toBeTruthy();
});

test("a running check shows its step and a timer that counts up each second", async () => {
  vi.useFakeTimers({ toFake: ["setInterval", "Date"] });
  vi.setSystemTime(new Date("2026-01-01T10:00:10Z"));
  backend({
    pull_request_diff: () =>
      prd({ checks: { state: "pending", failing: [], runs: [{ name: "test", state: "running", step: "Run vitest", startedAt: "2026-01-01T10:00:00Z", completedAt: null }] } }),
  });
  const { container, unmount } = view();
  await screen.findByRole("button", { name: "Merge" });
  await waitFor(() => expect(container.querySelector(".checks-timer")!.textContent).toBe("0:10"));
  expect(listed()).toEqual([]);
  fireEvent.click(button(/0 of 1 check passed, 1 running/));
  expect(container.querySelector(".checks-list")!.textContent).toBe("Run vitest");
  expect(container.querySelector('[aria-label="test: running"]')).toBeTruthy();
  act(() => vi.advanceTimersByTime(2000));
  expect(container.querySelector(".checks-timer")!.textContent).toBe("0:12");
  unmount();
});

test("a start time in the future times as zero", async () => {
  vi.useFakeTimers({ toFake: ["setInterval", "Date"] });
  vi.setSystemTime(new Date("2026-01-01T10:00:00Z"));
  backend({
    pull_request_diff: () =>
      prd({ checks: { state: "pending", failing: [], runs: [{ name: "test", state: "running", step: "s", startedAt: "2026-01-01T10:05:00Z" }] } }),
  });
  const { container } = view();
  await screen.findByRole("button", { name: "Merge" });
  expect(container.querySelector(".checks-timer")!.textContent).toBe("0:00");
});

test("failed checks with no runs listed name the failing checks", async () => {
  backend({ pull_request_diff: () => prd({ checks: { state: "failed", failing: ["lint", "test"] } }) });
  const { container } = view();
  await screen.findByRole("button", { name: "Merge" });
  expect(container.querySelector(".pr-meta > .muted:not(.pr-facts)")!.textContent).toBe("Checks failed: lint, test Checks failed: lint, test");
  expect(container.querySelector(".checks-panel")).toBeNull();
});

test("failed checks with runs listed show the runs only", async () => {
  backend({ pull_request_diff: () => prd({ checks: { state: "failed", failing: ["lint"], runs: [{ name: "lint", state: "failed", step: "lint" }] } }) });
  view();
  await screen.findByRole("button", { name: "Merge" });
  expect(screen.queryByText(/Checks failed:/)).toBeNull();
});

test("shut, the checks name only the failed ones; pressed, every one", async () => {
  const run = (name: string, state: string) => ({ name, state, step: name });
  backend({ pull_request_diff: () => prd({ checks: { state: "failed", failing: ["lint"], runs: [run("build", "passed"), run("lint", "failed"), run("test", "running")] } }) });
  view();
  const toggle = await screen.findByRole("button", { name: /1 of 3 checks passed, 1 failed, 1 running/ });
  expect(listed()).toEqual(["lint: failed"]);
  fireEvent.click(toggle);
  expect(toggle.getAttribute("aria-expanded")).toBe("true");
  expect(listed()).toEqual(["build: passed", "lint: failed", "test: running"]);
});

test("the bar has a segment for each check, passed first, then failed, cancelled and running", async () => {
  const run = (name: string, state: string, result?: string) => ({ name, state, result, step: name });
  const runs = [run("a", "running"), run("b", "failed", "cancelled"), run("c", "passed"), run("d", "failed"), run("e", "passed")];
  backend({ pull_request_diff: () => prd({ checks: { state: "failed", failing: ["d"], runs } }) });
  const { container } = view();
  await screen.findByRole("button", { name: /2 of 5 checks passed/ });
  expect([...container.querySelectorAll(".checks-bar i")].map((i) => i.className)).toEqual(["passed", "passed", "failed", "cancelled", "running"]);
});

test("shut, with no check failed or cancelled, the checks list nothing", async () => {
  const run = (name: string, state: string) => ({ name, state, step: name });
  backend({ pull_request_diff: () => prd({ checks: { state: "pending", failing: [], runs: [run("build", "passed"), run("test", "running")] } }) });
  const { container } = view();
  await screen.findByRole("button", { name: /1 of 2 checks passed, 1 running/ });
  expect(container.querySelector(".checks-list")).toBeNull();
});
