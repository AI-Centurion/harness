import { Dot } from "./Dot";

// The red dot of an agent's row: pulsing while it is blocked (`blocked`, its reason), steady while it only asks.
export const AgentDot = ({ asking, blocked }: { asking: boolean; blocked?: string | null }) =>
  blocked ? <Dot kind="blocked" label={blocked} /> : asking ? <Dot kind="asking" /> : null;
