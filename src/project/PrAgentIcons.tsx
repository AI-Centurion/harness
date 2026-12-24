import { unreadKey, type Worker } from "../util";
import { AgentIcon, ConversationIcon } from "../icons";
import { AgentDot, Dot } from "../queue";

type PrAgentIconsProps = { pr: number; agents: Worker[]; unread: Set<string>; expanded: boolean; onToggle: () => void };

// The agents on a pull request, at the right end of its row as on a project's: a speech bubble per conversation and a
// robot head per queue worker, or GitHub's mark for a worker that runs there. The dot says that the agent waits for the
// user or has news. Together they are one button, which shows and hides the agents' rows under the pull request.
export function PrAgentIcons({ pr, agents, unread, expanded, onToggle }: PrAgentIconsProps) {
  if (!agents.length) return null;
  const label = `${expanded ? "Hide" : "Show"} the agents on #${pr}`;
  return (
    <button className="row-toggle pr-agent-icons" aria-expanded={expanded} aria-label={label} title={label} onClick={onToggle}>
      {agents.map((w) => (
        <span key={w.id}>
          {w.state === "talking" ? <ConversationIcon /> : <AgentIcon onGitHub={w.agent_on_github} />}
          {w.agent_asking || w.agent_blocked ? <AgentDot asking={w.agent_asking} blocked={w.agent_blocked} /> : unread.has(unreadKey.worker(w.id)) && <Dot kind="unread" />}
        </span>
      ))}
    </button>
  );
}
