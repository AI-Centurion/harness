// The mock's follow session of a chat (src-tauri/src/follow.rs): the other people in it follow whoever is in this window
// when they click Follow me, and move their cursors and draw. With `?follow=following` one of them presents from the
// start, going from page to page; with `?follow=hidden` they are on a page this person was not invited to.
import type { Channel } from "@tauri-apps/api/core";
import { positionAt } from "../follow/anchors";
import type { FromMac, Page, Person } from "../follow/messages";
import type { Scenario } from "./scenarios";
import { OWNER_ME } from "./shared";

type Args = Record<string, unknown>;

const YOU = 1;
export const CURSOR_MS = 900;
export const PAGE_MS = 8000;
// Where the others point, as shares of the window's width and height.
const STOPS = [[0.45, 0.3], [0.5, 0.45], [0.4, 0.6], [0.55, 0.7], [0.8, 0.3]];

function presentedPages(s: Scenario): Page[] {
  const page = { project: "harness", view: null, brief: null, showBrief: false, archived: null };
  const [first, second] = s.items.filter((i) => i.project_id === "harness");
  return [
    { ...page, brief: first?.id ?? null },
    { ...page, brief: second?.id ?? null, showBrief: true },
  ];
}

export function followAnswers(s: Scenario, wanted = new URLSearchParams(location.search).get("follow")) {
  let send: (message: FromMac) => void = () => {};
  let people: Person[] = [];
  let presenter: number | null = null;
  let pageNumber = 1;
  let step = 0;
  let timers: ReturnType<typeof setInterval>[] = [];

  const sendPeople = () => send({ people, you: YOU, presenter });
  const setFollowing = (following: (id: number) => boolean) => (people = people.map((p) => ({ ...p, following: presenter !== null && p.id !== presenter && following(p.id) })));
  const isFollowing = () => people.some((p) => p.id === YOU && p.following);

  function sendPage() {
    if (!isFollowing()) return;
    if (wanted === "hidden") return send({ hidden: true });
    const pages = presentedPages(s);
    send({ view: { page_number: pageNumber, page: pages[pageNumber % pages.length], states: {} } });
  }
  function moveCursors() {
    step++;
    const others = people.filter((p) => p.id !== YOU && (p.following || p.id === presenter));
    const pointers = others.map((p, i) => {
      const [x, y] = STOPS[(step + i * 2) % STOPS.length];
      const at = (dx = 0) => positionAt(innerWidth * x + dx, innerHeight * y + dx / 3);
      const points = [0, 20, 40, 60, 80].map(at).filter((p) => p !== null);
      return { from: p.id, cursor: at(), ...(i === 0 && step % 3 === 0 && points.length && { lines: [{ id: step, points }] }) };
    });
    send({ pointers, page_number: pageNumber });
  }
  function present(id: number | null) {
    presenter = id;
    setFollowing(() => true);
    timers.forEach(clearInterval);
    timers = [];
    sendPeople();
    if (id === null) return;
    sendPage();
    timers = [setInterval(moveCursors, CURSOR_MS)];
    if (id !== YOU) timers.push(setInterval(() => (pageNumber++, sendPage()), PAGE_MS));
  }
  function setYouFollow(on: boolean) {
    setFollowing((id) => (id === YOU ? on : true));
    sendPeople();
    sendPage();
  }

  const received: Record<string, (message: Args) => void> = {
    present: () => present(YOU),
    stop_presenting: () => present(null),
    follow: () => setYouFollow(true),
    stop_following: () => setYouFollow(false),
  };
  return {
    join_follow_session: (a: Args) => {
      send = (message) => (a.onMessage as Channel<FromMac>).onmessage(message);
      const invited = s.shared.chats.find((c) => c.info.id === a.chat)?.invited ?? [];
      const names = [OWNER_ME.name, ...s.shared.people.filter((p) => invited.includes(p.login)).map((p) => p.name)].filter((n) => n !== s.shared.me.name);
      people = [s.shared.me.name, ...names].map((name, i) => ({ id: i + YOU, name, color: i, following: false }));
      setTimeout(() => (wanted && people.length > 1 ? present(people[1].id) : sendPeople()));
      return YOU;
    },
    send_to_follow_session: (a: Args) => received[(a.message as { op: string }).op]?.(a.message as Args),
    leave_follow_session: () => {
      timers.forEach(clearInterval);
      timers = [];
    },
  };
}
