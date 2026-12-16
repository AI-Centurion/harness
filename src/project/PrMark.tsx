import { ChecksMark, MergedMark } from "../diff";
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

// The mark before a pull request: merged, an agent waiting on it, or its checks.
export function PrMark({ p, agents, gap }: { p: FolderPr; agents: AgentWork[]; gap: boolean }) {
  if (p.state === "MERGED") return <MergedMark />;
  if (agents.length === 0 || p.checks.state === "pending" || agents.some((w) => w.working))
    return <ChecksMark checks={p.checks} conflict={p.mergeable === "CONFLICTING"} gap={gap} locked={p.mergeStateStatus === "BLOCKED"} />;
  return <span className="hourglass" role="img" aria-label="Waiting" title="Waiting">⏳</span>;
}
