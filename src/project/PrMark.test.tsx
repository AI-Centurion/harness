import { render } from "@testing-library/react";
import { expect, test } from "vitest";
import { type FolderPr } from "./folderPr";
import { PrMark } from "./PrMark";
import { findNextStep } from "./prState";
import { type AgentWork } from "./types";

const HOLD = "Automatic merge held: the description shows no screenshot of the interface change and gives no valid reason";
const RULE = "Checks passed. Merge blocked by a required review or branch rule";
const OPEN = "Open pull request, not ready to merge";

const pr = (over: Partial<FolderPr> = {}): FolderPr =>
  ({ number: 1, cwd: "/repo", state: "OPEN", mergeable: "MERGEABLE", mergeStateStatus: "CLEAN", checks: { state: "passed", failing: [], running: [] }, ...over }) as FolderPr;
const agent = (working: boolean) => ({ working }) as AgentWork;
const checks = (state: string, failing: string[] = []) => ({ state, failing, running: [] }) as unknown as FolderPr["checks"];

// The one icon drawn: its accessible label, its colour and the lines of its hover text.
const icon = (p: FolderPr, ready = false, agents: AgentWork[] = []) => {
  const { container, unmount } = render(<PrMark p={p} ready={ready} agents={agents} />);
  const icons = [...container.querySelectorAll("[role=img]")];
  expect(icons).toHaveLength(1);
  const drawn = { label: icons[0].getAttribute("aria-label"), tone: icons[0].getAttribute("class"), hover: icons[0].querySelector("title")!.textContent!.split("\n"), shape: icons[0].innerHTML.replace(/<title>.*<\/title>/s, "") };
  unmount();
  return drawn;
};

test.each([
  ["conflicts", pr({ mergeable: "CONFLICTING" }), false, "Has conflicts", "failed", "Fix"],
  ["failed checks", pr({ checks: checks("failed", ["ci", "lint"]) }), false, "Checks failed", "danger", "Fix"],
  ["missing screenshots", pr({ lacksScreenshots: true }), false, HOLD, "failed", "Fix"],
  ["ready", pr(), true, "Ready to merge", "passed", "Merge"],
  ["draft", pr({ isDraft: true }), false, "Draft", "neutral", "Wait"],
  ["running checks", pr({ checks: checks("pending") }), false, "Checks running", "neutral", "Wait"],
  ["a review asked for", pr({ awaitingReview: true }), false, "Waiting for review", "neutral", "Wait"],
  ["a review or branch rule", pr({ mergeStateStatus: "BLOCKED", mergeBlock: "rule" }), false, RULE, "neutral", "Wait"],
  ["another block", pr({ mergeStateStatus: "BLOCKED", mergeBlock: null }), false, "Checks passed. GitHub reports the merge as blocked", "neutral", "Wait"],
  ["no state known", pr({ checks: checks("none"), mergeable: undefined }), false, OPEN, "neutral", "Wait"],
])("the icon, colour and next step for %s", (_, p, ready, label, tone, step) => {
  expect(icon(p, ready)).toMatchObject({ label, tone: `mark ${tone}` });
  expect(findNextStep(p, ready)).toBe(step);
});

test("no two states draw the same shape", () => {
  const states = [
    pr({ mergeable: "CONFLICTING" }), pr({ checks: checks("failed") }), pr({ lacksScreenshots: true }), pr({ isDraft: true }), pr({ checks: checks("pending") }),
    pr({ awaitingReview: true }), pr({ mergeStateStatus: "BLOCKED" }), pr(), pr({ state: "MERGED" }),
  ];
  expect(new Set([icon(pr(), true).shape, ...states.map((p) => icon(p).shape)]).size).toBe(states.length + 1);
});

test("a merged pull request shows its merged mark, whatever else applies", () => {
  expect(icon(pr({ state: "MERGED", mergeable: "CONFLICTING", lacksScreenshots: true }), false, [agent(false)])).toMatchObject({ label: "Merged", hover: ["Merged into its parent pull request"] });
});

test("with several states, the one to fix first is drawn and the hover text names them all", () => {
  const all = pr({ mergeable: "CONFLICTING", checks: checks("failed", ["ci", "lint"]), lacksScreenshots: true, isDraft: true, awaitingReview: true });
  expect(icon(all)).toMatchObject({ label: "Has conflicts", hover: ["Has conflicts", "Checks failed: ci, lint", HOLD, "Draft", "Waiting for review"] });
  expect(icon(pr({ checks: checks("pending"), lacksScreenshots: true }))).toMatchObject({ label: HOLD, hover: [HOLD, "Checks running"] });
});

test("one that counts as ready keeps its tick while GitHub blocks the merge, with the reason in the hover text", () => {
  expect(icon(pr({ mergeStateStatus: "BLOCKED", mergeBlock: "rule" }), true)).toMatchObject({ label: "Ready to merge", hover: ["Ready to merge", RULE] });
});

test("the hover text says that its agent waits, with none working and no checks running", () => {
  const WAITS = "Its agent is waiting";
  expect(icon(pr(), true, [agent(false)]).hover).toEqual(["Ready to merge", WAITS]);
  expect(icon(pr({ checks: checks("failed", ["ci"]) }), false, [agent(false), agent(false)]).hover).toEqual(["Checks failed: ci", WAITS]);
  expect(icon(pr(), false, [agent(false), agent(true)]).hover).toEqual([OPEN]);
  expect(icon(pr({ checks: checks("pending") }), false, [agent(false)]).hover).toEqual(["Checks running"]);
});
