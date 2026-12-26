import { BlockedMergeMark, ConflictMark, FailedChecksMark, MergedMark, OpenPrMark, ScreenshotHoldMark } from "../diff";
import { type FolderPr } from "./folderPr";
import { type AgentWork } from "./types";

// What the status line says of the agents working on a pull request: one agent's newest step, never its item's title,
// which reads as the agent's prompt.
const describeWorkingAgents = (on: AgentWork[]) => (on.length === 1 ? on[0].text || "Working…" : "Agents are working on this");

export type PrStatus = { text: string; agent?: AgentWork };

// What is spinning on a pull request, for the line under its row: the agents' step (with the first agent working, whose
// pane the line opens), else running checks.
export function prStatus(p: FolderPr, agents: AgentWork[]): PrStatus | null {
  if (p.state === "MERGED") return null;
  const working = agents.filter((w) => w.working);
  if (working.length) return { text: describeWorkingAgents(working), agent: working[0] };
  return p.checks.state === "pending" ? { text: "Running checks" } : null;
}

// Whether the agents on the open pull request `p` wait: there are some, none is working and no checks are running.
const waitsOnAgents = (p: FolderPr, agents: AgentWork[]) => agents.length > 0 && p.checks.state !== "pending" && !agents.some((w) => w.working);

// The marks of what is wrong with the open pull request `p`: conflicts, failing checks, a blocked merge, missing screenshots.
const markProblems = (p: FolderPr) => (
  <>
    {p.mergeable === "CONFLICTING" && <ConflictMark checks={p.checks} />}
    {p.checks.state === "failed" && p.mergeable !== "CONFLICTING" && <FailedChecksMark failing={p.checks.failing} />}
    {p.checks.state === "passed" && p.mergeStateStatus === "BLOCKED" && <BlockedMergeMark reason={p.mergeBlock} />}
    {p.lacksScreenshots && <ScreenshotHoldMark />}
  </>
);

// The marks before a pull request: merged, or the open icon followed by what is wrong with it or an agent waiting on it.
export function PrMark({ p, agents }: { p: FolderPr; agents: AgentWork[] }) {
  if (p.state === "MERGED") return <MergedMark />;
  return (
    <>
      <OpenPrMark />
      {markProblems(p)}
      {waitsOnAgents(p, agents) && <span className="hourglass" role="img" aria-label="Waiting" title="Waiting">⏳</span>}
    </>
  );
}
