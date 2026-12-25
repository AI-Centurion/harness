// A follow session's stream to a Mac the test plays: `vi.mock("../transport/followStream", () => import("./follow.helpers"))`.
import { type FromMac, type Page, type Person } from "./messages";

type Stream = { chat: number; sent: Record<string, unknown>[]; ended: boolean; receive(message: FromMac): void; lose(refused?: string): void };
export const streams: Stream[] = [];
export const lastStream = () => streams.at(-1)!;

export function openFollowStream(chat: number, onMessage: (message: FromMac) => void, onEnd: (refused?: string) => void) {
  const stream: Stream = { chat, sent: [], ended: false, receive: onMessage, lose: onEnd };
  streams.push(stream);
  return { send: (message: Record<string, unknown>) => void stream.sent.push(message), end: () => void (stream.ended = true) };
}

export const PAGE: Page = { project: "p1", view: null, brief: null, showBrief: false, archived: null };
// Will is this window's person, Priya the other one.
export const WILL = 1;
export const PRIYA = 2;
export function peopleMessage(presenter: number | null, following: number[] = []): FromMac {
  const person = (id: number, name: string): Person => ({ id, name, color: id - 1, following: following.includes(id) });
  return { you: WILL, presenter, people: [person(WILL, "Will"), person(PRIYA, "Priya")] };
}
export const viewMessage = (page: Page | null, states: Record<string, unknown> = {}, page_number = 1): FromMac => ({ view: { page_number, page, states } });

// Elements at given places, as jsdom lays nothing out: `[element, left, top, width, height]`, the front one last.
export function layOut(...places: [Element, number, number, number, number][]) {
  for (const [element, left, top, width, height] of places) {
    element.getBoundingClientRect = () => new DOMRect(left, top, width, height);
  }
  document.elementsFromPoint = (x, y) =>
    places
      .filter(([, left, top, width, height]) => x >= left && x < left + width && y >= top && y < top + height)
      .map(([element]) => element)
      .reverse();
  document.elementFromPoint = (x, y) => document.elementsFromPoint(x, y)[0] ?? null;
}
