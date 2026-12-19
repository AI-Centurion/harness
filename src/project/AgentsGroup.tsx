import { type Ref } from "react";
import { unreadKey, type Worker } from "../util";
import { AgentIcon } from "../icons";
import { Group } from "./Group";
import { type AgentRowProps, AgentWithTree } from "./AgentWithTree";

// The Agents group's dot: pulsing red while one is blocked, red while one asks, blue while one has something unread.
export const pickAgentsDot = (running: Worker[], unread: Set<string>) =>
  running.some((w) => w.agent_blocked)
    ? "blocked"
    : running.some((w) => w.agent_asking)
      ? "asking"
      : running.some((w) => unread.has(unreadKey.worker(w.id)))
        ? "unread"
        : undefined;

type AgentsGroupProps = AgentRowProps & {
  project: string;
  // Every agent of the project, which the group's count and dot cover, including those shown under a pull request row.
  all: Worker[];
  // The agents with no pull request row to sit under; only these are listed here.
  running: Worker[];
  fetches: number;
  busy: boolean;
  // Gets the group's header, where an agent leaving a pull request's row flies to.
  headRef: Ref<HTMLElement>;
};

export function AgentsGroup({ project, all, running, fetches, busy, headRef, ...row }: AgentsGroupProps) {
  const ordered = [...running.filter((w) => w.state !== "talking"), ...running.filter((w) => w.state === "talking")];
  return (
    <Group project={project} text="Agents" icon={<AgentIcon />} fetches={fetches} busy={busy} headRef={headRef} count={all.length} dot={pickAgentsDot(all, row.unread)}>
      <ul>
        {ordered.map((w) => (
          <AgentWithTree key={`worker-${w.id}`} w={w} {...row} />
        ))}
      </ul>
    </Group>
  );
}
