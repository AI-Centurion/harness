import { type CSSProperties } from "react";
import { type Worker } from "../util";
import { type FolderPr } from "./folderPr";
import { type AgentRowProps, AgentWithTree } from "./AgentWithTree";

// The agents on a pull request, under its row while Agents is collapsed, one step further in than the row.
export function PrAgents({ p, depth, agents, ...row }: AgentRowProps & { p: FolderPr; depth: number; agents: Worker[] | undefined }) {
  if (!agents?.length) return null;
  return (
    <li className="pr-agents" style={{ "--depth": depth } as CSSProperties}>
      <ul>
        {agents.map((w) => (
          <AgentWithTree key={`worker-${w.id}`} w={w} {...row} />
        ))}
      </ul>
    </li>
  );
}
