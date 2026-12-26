import { render } from "@testing-library/react";
import { expect, test } from "vitest";
import { type FolderPr } from "./folderPr";
import { PrMark } from "./PrMark";
import { type AgentWork } from "./types";

const HOLD = "Automatic merge held: the description shows no screenshot of the interface change and gives no valid reason";

const pr = (over: Partial<FolderPr> = {}): FolderPr =>
  ({ number: 1, cwd: "/repo", state: "OPEN", mergeable: "MERGEABLE", mergeStateStatus: "CLEAN", checks: { state: "passed", failing: [], running: [] }, ...over }) as FolderPr;
const agent = (working: boolean) => ({ working }) as AgentWork;
const checks = (state: string, failing: string[] = []) => ({ state, failing, running: [] }) as unknown as FolderPr["checks"];

// The names of the marks drawn, in order, and the hourglass's.
const marks = (p: FolderPr, agents: AgentWork[] = []) => {
  const { container, unmount } = render(<PrMark p={p} agents={agents} />);
  const names = [...container.querySelectorAll("[role=img]")].map((m) => m.getAttribute("aria-label"));
  const titles = [...container.querySelectorAll("title")].map((t) => t.textContent);
  unmount();
  return { names, titles };
};

test("a merged pull request shows its merged mark alone", () => {
  expect(marks(pr({ state: "MERGED", mergeable: "CONFLICTING", lacksScreenshots: true }), [agent(false)]).names).toEqual(["Merged"]);
});

test("an open pull request shows the open mark and then each thing wrong with it", () => {
  expect(marks(pr()).names).toEqual(["Open pull request"]);
  expect(marks(pr({ mergeable: "CONFLICTING", checks: checks("failed", ["ci"]) })).names).toEqual(["Open pull request", "Has conflicts"]);
  const failed = marks(pr({ checks: checks("failed", ["ci", "lint"]) }));
  expect(failed.names).toEqual(["Open pull request", "Checks failed"]);
  expect(failed.titles).toContain("Checks failed: ci, lint");
  expect(marks(pr({ mergeStateStatus: "BLOCKED", mergeBlock: "rule" })).names).toEqual(["Open pull request", "Checks passed. Merge blocked by a required review or branch rule"]);
  expect(marks(pr({ mergeStateStatus: "BLOCKED", checks: checks("pending") })).names).toEqual(["Open pull request"]);
  expect(marks(pr({ mergeStateStatus: "BEHIND" })).names).toEqual(["Open pull request"]);
});

test("a pull request held for its screenshots shows the camera with the reason", () => {
  const held = marks(pr({ lacksScreenshots: true }));
  expect(held.names).toEqual(["Open pull request", HOLD]);
  expect(held.titles).toContain(HOLD);
  expect(marks(pr({ lacksScreenshots: false })).names).toEqual(["Open pull request"]);
});

test("the hourglass shows while agents on it wait, with none working and no checks running", () => {
  expect(marks(pr(), [agent(false)]).names).toEqual(["Open pull request", "Waiting"]);
  expect(marks(pr({ checks: checks("failed") }), [agent(false), agent(false)]).names).toEqual(["Open pull request", "Checks failed", "Waiting"]);
  expect(marks(pr(), []).names).toEqual(["Open pull request"]);
  expect(marks(pr(), [agent(false), agent(true)]).names).toEqual(["Open pull request"]);
  expect(marks(pr({ checks: checks("pending") }), [agent(false)]).names).toEqual(["Open pull request"]);
});
