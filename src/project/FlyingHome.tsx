import { type CSSProperties, type RefObject, useLayoutEffect, useRef, useState } from "react";
import { type Worker } from "../util";
import { type AgentRowProps, AgentWithTree } from "./AgentWithTree";

// How long the flight lasts at most (as `fly-home` in 02e-groups.css, with some to spare) before its copy goes anyway.
const FLIGHT_MS = 600;

const idsOf = (ws: Worker[]) => ws.map((w) => w.id).join(" ");
const isIn = (ws: Worker[]) => (w: Worker) => ws.some((x) => x.id === w.id);

// The agents that have just left a pull request's row because they stopped working (`homeward` gives each such
// agent as it is now), until `land` takes each away. One that works again comes back among `agents`, so it is
// dropped here.
export function useLeavingAgents(agents: Worker[], homeward: (id: number) => Worker | undefined) {
  const [shownBefore, setShownBefore] = useState(agents);
  const [leaving, setLeaving] = useState<Worker[]>([]);
  if (idsOf(shownBefore) !== idsOf(agents)) {
    setShownBefore(agents);
    const gone = shownBefore.flatMap((w) => (isIn(agents)(w) ? [] : (homeward(w.id) ?? [])));
    if (gone.length) setLeaving((ws) => [...ws.filter((w) => !isIn(gone)(w)), ...gone]);
  }
  const land = (id: number) => setLeaving((ws) => ws.filter((w) => w.id !== id));
  return { leaving: leaving.filter((w) => !isIn(agents)(w)), land };
}

// A copy of an agent and its tree, flying from where it sat to the Agents group's header (`home`) while it fades,
// its height closing so the rows below slide up. It takes no clicks; `onLanded` takes it away when the flight ends.
export function FlyingAgent({ w, home, onLanded, ...row }: AgentRowProps & { w: Worker; home: RefObject<HTMLElement | null>; onLanded: () => void }) {
  const li = useRef<HTMLLIElement>(null);
  const [flight, setFlight] = useState<CSSProperties>();
  const landed = useRef(onLanded);
  landed.current = onLanded;
  useLayoutEffect(() => {
    const from = li.current!.getBoundingClientRect();
    const to = home.current?.getBoundingClientRect() ?? from;
    setFlight({ "--fly-x": `${to.left - from.left}px`, "--fly-y": `${to.top - from.top}px`, "--fly-h": `${from.height}px` } as CSSProperties);
    const timer = setTimeout(() => landed.current(), FLIGHT_MS);
    return () => clearTimeout(timer);
  }, []);
  return (
    <li ref={li} className={flight ? "flying-home" : undefined} style={flight} aria-hidden="true" inert onAnimationEnd={(e) => e.target === e.currentTarget && onLanded()}>
      <ul>
        <AgentWithTree w={w} {...row} />
      </ul>
    </li>
  );
}
