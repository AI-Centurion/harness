import type { QueueItem } from "../util";
import { Dot } from "./Dot";

// Whether an agent's row has a red dot: it is blocked, or it asks the user something.
export const agentWaits = (w: Pick<QueueItem, "agent_asking" | "agent_blocked">) => w.agent_asking || !!w.agent_blocked;

// The red dot of an agent's row: pulsing while it is blocked (`blocked`, its reason), steady while it only asks.
export const AgentDot = ({ asking, blocked }: { asking: boolean; blocked?: string | null }) =>
  blocked ? <Dot kind="blocked" label={blocked} /> : asking ? <Dot kind="asking" /> : null;
