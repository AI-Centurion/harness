import { type CSSProperties } from "react";
import { AgentIcon } from "../icons";
import { type PrStatus } from "./PrMark";

// The line under a pull request's row: its spinner under the row's title, and what is running after it. With an agent
// working, it shows the agent's number and opens the agent's pane; running checks alone is not a button.
export function PrStatusLine({ status, depth, onOpenAgent }: { status: PrStatus; depth: number; onOpenAgent: (item: number) => void }) {
  const style = { "--depth": depth } as CSSProperties;
  const { text, agent } = status;
  const body = (
    <>
      <span className="spinner" aria-hidden="true" />
      {agent && <AgentIcon label="Worker" number={agent.number} name={agent.agentName} onGitHub={agent.onGitHub} />}
      <span className="pr-status-text" title={text}>{text}</span>
    </>
  );
  if (!agent) return <div className="pr-status" style={style}>{body}</div>;
  return <button className="pr-status" style={style} onClick={() => onOpenAgent(agent.item)}>{body}</button>;
}
