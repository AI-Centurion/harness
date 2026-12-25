// Everyone's cursor and lines, by where they point rather than by pixels, and this person's own on their way to the others.
import { positionAt } from "./anchors";
import { type Line, type Pointer, type Position } from "./messages";
import { followSession, isFollowing, isPresenting, onPointers, send, subscribeFollow } from "./session";

export type DrawnLine = { from: number; id: number; points: Position[]; lastDrawn: number };

// How long a line stays after its last point, and how much of that it takes to fade.
export const LINE_MS = 4000;
export const FADE_MS = 2500;
// Points closer together than this change nothing that shows.
const POINT_GAP = 3;

let cursors = new Map<number, Position>();
let lines: DrawnLine[] = [];
const listeners = new Set<() => void>();
const changed = () => listeners.forEach((l) => l());

export const cursorsNow = () => cursors;
export function linesNow() {
  const now = Date.now();
  if (lines.some((l) => now - l.lastDrawn > LINE_MS)) lines = lines.filter((l) => now - l.lastDrawn <= LINE_MS);
  return lines;
}
export function onPointersChanged(listener: () => void) {
  listeners.add(listener);
  return () => void listeners.delete(listener);
}

function addPoints(from: number, { id, points }: Line) {
  const line = lines.find((l) => l.from === from && l.id === id);
  if (line) {
    line.points = [...line.points, ...points];
    line.lastDrawn = Date.now();
  } else lines = [...lines, { from, id, points, lastDrawn: Date.now() }];
}

onPointers((pointers: Pointer[]) => {
  for (const { from, cursor, lines: sent } of pointers) {
    if (cursor) cursors.set(from, cursor);
    else if (cursor === null) cursors.delete(from);
    sent?.forEach((line) => addPoints(from, line));
  }
  changed();
});

// Cursors of people who left or stopped following go, and all of them when the presenting ends or
// the presenter goes to a page this person may not see.
subscribeFollow(() => {
  const { people, presenter, hidden } = followSession();
  const here = !hidden && (isPresenting() || isFollowing()) ? people.filter((p) => p.following || p.id === presenter).map((p) => p.id) : [];
  if (!here.length) lines = [];
  cursors = new Map([...cursors].filter(([id]) => here.includes(id)));
  changed();
});

let mouse: { x: number; y: number } | null = null;
let sentCursor = "null";
let drawing: { id: number; x: number; y: number } | null = null;
let lineId = Date.now();
let unsent: Line[] = [];

export const moveCursor = (to: { x: number; y: number } | null) => void (mouse = to);

export function startLine(x: number, y: number) {
  drawing = { id: ++lineId, x: Infinity, y: Infinity };
  extendLine(x, y);
}
export function extendLine(x: number, y: number) {
  if (!drawing || Math.hypot(x - drawing.x, y - drawing.y) < POINT_GAP) return;
  const position = positionAt(x, y);
  if (!position) return;
  Object.assign(drawing, { x, y });
  const { id } = drawing;
  const waiting = unsent.find((l) => l.id === id);
  if (waiting) waiting.points.push(position);
  else unsent.push({ id, points: [position] });
  addPoints(followSession().you!, { id, points: [position] });
  changed();
}
export const endLine = () => void (drawing = null);

// Sends where this person points and what they drew since the last time; nothing when neither changed.
export function sendPointer() {
  const cursor = mouse && positionAt(mouse.x, mouse.y);
  const now = JSON.stringify(cursor);
  if (now === sentCursor && !unsent.length) return;
  send({ op: "pointer", page_number: followSession().pageNumber, ...(now !== sentCursor && { cursor }), ...(unsent.length && { lines: unsent }) });
  sentCursor = now;
  unsent = [];
}
// The next cursor goes out even if it is where the last one was: it is on another page, or for other people.
export const forgetSentCursor = () => void (sentCursor = "null");
