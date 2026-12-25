import { useEffect, useReducer } from "react";
import { elementNamed, pointOf } from "./anchors";
import { type Person, type Position } from "./messages";
import { personColor, personStyle } from "./personColor";
import { cursorsNow, type DrawnLine, FADE_MS, LINE_MS, linesNow, onPointersChanged } from "./pointers";
import { useFollowSession, useIsFollowing, useIsPresenting } from "./session";

// Redraws for what moves without a word: rows that load, menus that open, lines that fade.
const REDRAW_MS = 250;

// Everyone's cursor and lines over the page. Presses go through it to what is under it.
export function PointerLayer() {
  const following = useIsFollowing();
  const presenting = useIsPresenting();
  return following || presenting ? <Pointers /> : null;
}

function Pointers() {
  const people = useFollowSession((s) => s.people);
  const you = useFollowSession((s) => s.you);
  const [, redraw] = useReducer((n: number) => n + 1, 0);
  useEffect(() => {
    const timer = setInterval(() => (cursorsNow().size || linesNow().length) && redraw(), REDRAW_MS);
    const stop = onPointersChanged(redraw);
    addEventListener("scroll", redraw, { capture: true, passive: true });
    addEventListener("resize", redraw);
    return () => {
      clearInterval(timer);
      stop();
      removeEventListener("scroll", redraw, true);
      removeEventListener("resize", redraw);
    };
  }, []);

  // Each element is looked up once a draw, as a line's points are mostly on the same one.
  const found = new Map<string, Element | null>();
  const find = (anchor: string) => {
    if (!found.has(anchor)) found.set(anchor, elementNamed(anchor));
    return found.get(anchor)!;
  };
  return (
    <div className="pointer-layer" aria-hidden="true">
      <svg>
        {linesNow().map((line) => (
          <LineDrawing key={`${line.from}:${line.id}`} line={line} person={people.find((p) => p.id === line.from)} find={find} />
        ))}
      </svg>
      {people.map((p) => p.id !== you && <Cursor key={p.id} person={p} at={cursorsNow().get(p.id)} find={find} />)}
    </div>
  );
}

type Find = (anchor: string) => Element | null;

function Cursor({ person, at, find }: { person: Person; at?: Position; find: Find }) {
  const point = at && pointOf(at, find);
  if (!point || !shows(point)) return null;
  return (
    <div className="person-cursor" style={{ ...personStyle(person.color), transform: `translate(${point.x}px, ${point.y}px)` }}>
      <svg viewBox="0 0 16 16">
        <path d="M1 1 L1 13 L4.5 9.8 L7 15 L9.4 13.9 L7 8.8 L12 8.6 Z" />
      </svg>
      <span>{person.name}</span>
    </div>
  );
}

// Whether what is pointed at shows there, not scrolled away or behind something else.
function shows({ x, y, element }: { x: number; y: number; element: Element }) {
  const top = document.elementFromPoint?.(x, y);
  return !!top && (element.contains(top) || top.contains(element));
}

function LineDrawing({ line, person, find }: { line: DrawnLine; person?: Person; find: Find }) {
  if (!person) return null;
  const points = line.points.map((p) => pointOf(p, find)).filter((p) => p !== null);
  if (!points.length) return null;
  const left = line.lastDrawn + LINE_MS - Date.now();
  const color = personColor(person.color);
  const opacity = 0.7 * Math.max(0, Math.min(1, left / FADE_MS));
  // A click with no drag.
  if (line.points.length === 1) return <circle className="drawn-mark" cx={points[0].x} cy={points[0].y} r="9" stroke={color} fill={color} style={{ opacity }} />;
  return <polyline className="drawn-line" points={points.map((p) => `${p.x},${p.y}`).join(" ")} stroke={color} style={{ opacity }} />;
}
