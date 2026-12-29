import { useEffect, useLayoutEffect, useRef, type RefObject } from "react";
import { scrollToFirstUnread } from "../chat/firstUnread";
import { useUserScroll } from "../log/useUserScroll";

// Within this many pixels of the end, a list the user scrolled counts as at its end.
const NEAR_END_PX = 24;

// Where the user left each Slack thread's list, by thread id: at its end, or scrolled up to `top`; `landed` when it was
// put there at its first unread line rather than by the user. Kept across tabs and remounts for as long as the app runs.
const scrollSpots = new Map<number, { pinned: boolean; top: number; landed?: boolean }>();

// Keeps a Slack thread's list at its newest message as messages, the unseen line and images come in, and as the list
// changes height, unless the user scrolled up: then it stays where they left it, also after switching tabs and back.
// While `unread` (it showed with unread messages), it first starts at its line marked `data-first-unread`, once each
// time, and stays there as images load; shown again without, it starts at its newest message unless the user scrolled
// it. `content` changes whenever the messages shown do. The returned handlers go on the list.
export function useSlackScroll(list: RefObject<HTMLElement | null>, thread: number, unread: boolean, content: unknown[]) {
  const userScroll = useUserScroll();
  // The thread to start at its first unread line, until it has.
  const landing = useRef<number | null>(null);
  useLayoutEffect(() => void (landing.current = unread ? thread : null), [thread, unread]);
  useLayoutEffect(() => {
    if (scrollSpots.get(thread)?.landed) scrollSpots.delete(thread);
  }, [thread]);
  const place = () => {
    const el = list.current;
    if (!el) return;
    if (landAtFirstUnread(el, thread, landing.current === thread)) landing.current = null;
    else returnToSpot(el, thread);
  };
  useLayoutEffect(place, [thread, unread, ...content]);
  useEffect(() => {
    const el = list.current;
    if (!el) return;
    const o = new ResizeObserver(place);
    o.observe(el);
    return () => o.disconnect();
  }, [thread]);
  const onScroll = () => {
    const el = list.current;
    if (el && userScroll.byUser()) keepSpot(el, thread);
  };
  // A message's image loading makes the list taller.
  return { ...userScroll.handlers, onScroll, onLoadCapture: place };
}

// Puts the line marked `data-first-unread` at the top of `el`, the list of `thread`, while `landing` or after it landed
// there: landed, it keeps the line at the top as the list changes height, until the user scrolls. False, leaving `el`
// as it was, when it is neither or has no such line.
function landAtFirstUnread(el: HTMLElement, thread: number, landing: boolean) {
  if (!(landing || scrollSpots.get(thread)?.landed) || !scrollToFirstUnread(el)) return false;
  scrollSpots.set(thread, { pinned: false, top: el.scrollTop, landed: true });
  return true;
}

// Puts `el`, the list of `thread`, where the user left it: at its end unless they scrolled up.
function returnToSpot(el: HTMLElement, thread: number) {
  const spot = scrollSpots.get(thread) ?? { pinned: true, top: 0 };
  el.scrollTop = spot.pinned ? el.scrollHeight : spot.top;
}

// Keeps where the user scrolled `el`, the list of `thread`: at its end when within `NEAR_END_PX` of it.
function keepSpot(el: HTMLElement, thread: number) {
  const pinned = el.scrollHeight - el.scrollTop - el.clientHeight < NEAR_END_PX;
  scrollSpots.set(thread, { pinned, top: el.scrollTop });
}
