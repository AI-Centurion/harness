import { useEffect, useLayoutEffect, type RefObject } from "react";
import { useUserScroll } from "../log/useUserScroll";

// Within this many pixels of the end, a list the user scrolled counts as at its end.
const NEAR_END_PX = 24;

// Where the user left each Slack thread's list, by thread id: at its end, or scrolled up to `top`. Kept across tabs
// and remounts for as long as the app runs.
const scrollSpots = new Map<number, { pinned: boolean; top: number }>();

// Keeps a Slack thread's list at its newest message as messages, the unseen line and images come in, and as the list
// changes height, unless the user scrolled up: then it stays where they left it, also after switching tabs and back.
// `content` changes whenever the messages shown do. The returned handlers go on the list.
export function useSlackScroll(list: RefObject<HTMLElement | null>, thread: number, content: unknown[]) {
  const userScroll = useUserScroll();
  const place = () => {
    const el = list.current;
    if (!el) return;
    const spot = scrollSpots.get(thread) ?? { pinned: true, top: 0 };
    el.scrollTop = spot.pinned ? el.scrollHeight : spot.top;
  };
  useLayoutEffect(place, [thread, ...content]);
  useEffect(() => {
    const el = list.current;
    if (!el) return;
    const o = new ResizeObserver(place);
    o.observe(el);
    return () => o.disconnect();
  }, [thread]);
  const onScroll = () => {
    const el = list.current;
    if (!el || !userScroll.byUser()) return;
    const pinned = el.scrollHeight - el.scrollTop - el.clientHeight < NEAR_END_PX;
    scrollSpots.set(thread, { pinned, top: el.scrollTop });
  };
  // A message's image loading makes the list taller.
  return { ...userScroll.handlers, onScroll, onLoadCapture: place };
}
