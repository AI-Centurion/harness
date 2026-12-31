import { MarkIcon, type MarkTone, MergedMark, WARNING_PATH } from "../diff";
import { type FolderPr } from "./folderPr";
import { describePrState, type PrState } from "./prState";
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

const ICONS: Record<Exclude<PrState["name"], "merged">, { tone: MarkTone; path: string }> = {
  conflicts: { tone: "failed", path: WARNING_PATH },
  // A cross.
  failed: { tone: "danger", path: "M3 3l6 6M9 3l-6 6" },
  // A camera.
  screenshots: { tone: "failed", path: "M1 3.5h2.5l1-1.5h3l1 1.5H11v6.5H1zM4.3 6.6a1.7 1.7 0 1 0 3.4 0a1.7 1.7 0 1 0-3.4 0" },
  // A tick.
  ready: { tone: "passed", path: "M2 6.5l2.7 2.7L10 3.5" },
  // A pencil.
  draft: { tone: "neutral", path: "M1.5 10.5l.6-2.6L8 2l2 2-5.9 5.9z" },
  // A clock.
  checks: { tone: "neutral", path: "M1.5 6a4.5 4.5 0 1 0 9 0a4.5 4.5 0 1 0-9 0M6 3.5V6l1.7 1" },
  // An eye.
  review: { tone: "neutral", path: "M1 6s2-3.5 5-3.5S11 6 11 6 9 9.5 6 9.5 1 6 1 6zM4.8 6a1.2 1.2 0 1 0 2.4 0a1.2 1.2 0 1 0-2.4 0" },
  // A no entry sign: a ring with a bar.
  blocked: { tone: "neutral", path: "M1.5 6a4.5 4.5 0 1 0 9 0a4.5 4.5 0 1 0-9 0M3.5 6h5" },
  // An empty ring.
  open: { tone: "neutral", path: "M2.5 6a3.5 3.5 0 1 0 7 0a3.5 3.5 0 1 0-7 0" },
};

// The icon before a pull request, for its state.
export function PrMark({ p, ready, agents }: { p: FolderPr; ready: boolean; agents: AgentWork[] }) {
  const { name, label, hoverText } = describePrState(p, ready, agents);
  return name === "merged" ? <MergedMark /> : <MarkIcon {...ICONS[name]} label={label} tooltip={hoverText} />;
}
