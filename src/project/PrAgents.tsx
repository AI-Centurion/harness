import { type CSSProperties, type RefObject } from "react";
import { type Worker } from "../util";
import { type FolderPr } from "./folderPr";
import { type AgentRowProps, AgentWithTree } from "./AgentWithTree";
import { FlyingAgent, useLeavingAgents } from "./FlyingHome";

type PrAgentsProps = AgentRowProps & {
  p: FolderPr;
  depth: number;
  agents: Worker[] | undefined;
  // The agent with an id, when it has left this row to go back to the collapsed Agents group (`usePlacedAgents`).
  homeward: (id: number) => Worker | undefined;
  // The Agents group's header, where a leaving agent flies to.
  home: RefObject<HTMLElement | null>;
};

// The working agents on a pull request, under its row while Agents is collapsed, one step further in than the row;
// then the ones that just stopped, flying back to Agents.
export function PrAgents({ p, depth, agents = [], homeward, home, ...row }: PrAgentsProps) {
  const { leaving, land } = useLeavingAgents(agents, homeward);
  if (!agents.length && !leaving.length) return null;
  return (
    <li className="pr-agents" style={{ "--depth": depth } as CSSProperties}>
      <ul>
        {agents.map((w) => (
          <AgentWithTree key={`worker-${w.id}`} w={w} {...row} />
        ))}
        {leaving.map((w) => (
          <FlyingAgent key={`leaving-${w.id}`} w={w} home={home} onLanded={() => land(w.id)} {...row} />
        ))}
      </ul>
    </li>
  );
}
