import { describeBlockedMerge, describeChecksPassedBlock, SCREENSHOT_HOLD } from "../diff";
import { type FolderPr } from "./folderPr";
import { type AgentWork } from "./types";

type StateName = "merged" | "conflicts" | "failed" | "screenshots" | "ready" | "draft" | "checks" | "review" | "blocked" | "open";
type State = { name: StateName; label: string; detail?: string };
export type PrState = { name: StateName; label: string; hoverText: string };

export type NextStep = "Merge" | "Fix" | "Wait";
export const NEXT_STEPS: NextStep[] = ["Merge", "Fix", "Wait"];

const listProblems = (p: FolderPr): (State | false | undefined)[] => [
  p.mergeable === "CONFLICTING" && { name: "conflicts", label: "Has conflicts" },
  p.checks.state === "failed" && { name: "failed", label: "Checks failed", detail: `Checks failed: ${p.checks.failing.join(", ")}` },
  p.lacksScreenshots && { name: "screenshots", label: SCREENSHOT_HOLD },
];

// Whether GitHub blocks the merge of `p` while no checks are running or failing.
const isMergeBlocked = (p: FolderPr) => p.mergeStateStatus === "BLOCKED" && (p.checks.state === "passed" || p.checks.state === "none");

// What the open pull request `p` waits for.
const listWaits = (p: FolderPr): (State | false | undefined)[] => [
  p.isDraft && { name: "draft", label: "Draft" },
  p.checks.state === "pending" && { name: "checks", label: "Checks running" },
  p.awaitingReview && { name: "review", label: "Waiting for review" },
  isMergeBlocked(p) && { name: "blocked", label: p.checks.state === "passed" ? describeChecksPassedBlock(p.mergeBlock) : describeBlockedMerge(p.mergeBlock) },
];

// Whether the agents on the open pull request `p` wait: there are some, none is working and no checks are running.
const waitsOnAgents = (p: FolderPr, agents: AgentWork[]) => agents.length > 0 && p.checks.state !== "pending" && !agents.some((w) => w.working);

// The state a pull request's icon shows, with every other one that applies in the hover text, a line each. What needs
// fixing comes first. One that counts as ready is `ready` only while GitHub does not block its merge; else it is `blocked`.
export function describePrState(p: FolderPr, ready: boolean, agents: AgentWork[] = []): PrState {
  if (p.state === "MERGED") return { name: "merged", label: "Merged", hoverText: "Merged into its parent pull request" };
  const states = [...listProblems(p), ready && p.mergeStateStatus !== "BLOCKED" && { name: "ready" as const, label: "Ready to merge" }, ...listWaits(p)].filter((s) => !!s);
  if (!states.length) states.push({ name: "open", label: "Open pull request, not ready to merge" });
  const lines = states.map(({ label, detail = label }) => detail);
  if (waitsOnAgents(p, agents)) lines.push("Its agent is waiting");
  return { name: states[0].name, label: states[0].label, hoverText: lines.join("\n") };
}

// The "Next step" group of a pull request.
export function findNextStep(p: FolderPr, ready: boolean): NextStep {
  const { name } = describePrState(p, ready);
  if (name === "ready") return "Merge";
  return name === "conflicts" || name === "failed" || name === "screenshots" ? "Fix" : "Wait";
}
