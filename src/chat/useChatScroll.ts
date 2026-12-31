import { type RefObject, useEffect, useRef } from "react";
import { scrollToFirstUnread } from "./firstUnread";

// Within this many pixels of the end, the list counts as at its end.
const NEAR_END_PX = 24;

// Places a chat's list each time the chat shows (`showing`: its id while it shows, else null): at the first line that
// was unread, else at the end. A new line then takes it to the end, and so does the list getting shorter, as the
// message box grows, while it was at its end. Returns what places it again, for when an image loads and makes the list
// taller.
export function useChatScroll(list: RefObject<HTMLElement | null>, showing: number | null, count: number) {
  const placedFor = useRef<number | null>(null);
  const atUnread = useRef(false);
  const place = () => {
    const el = list.current;
    if (el && !(atUnread.current && scrollToFirstUnread(el))) el.scrollTo?.(0, el.scrollHeight);
  };
  useEffect(() => {
    atUnread.current = showing !== null && placedFor.current !== showing;
    placedFor.current = showing;
    place();
  }, [showing, count]);
  useStayAtEndOnResize(list, showing);
  return place;
}

// Keeps `list` at its end when it changes size, as the message box under it grows or shrinks, if it was at its end.
function useStayAtEndOnResize(list: RefObject<HTMLElement | null>, showing: number | null) {
  useEffect(() => {
    const el = list.current;
    if (!el) return;
    const isAtEnd = () => el.scrollHeight - el.scrollTop - el.clientHeight < NEAR_END_PX;
    let atEnd = isAtEnd();
    const noteWhetherAtEnd = () => void (atEnd = isAtEnd());
    // It fires only in a browser, where lists have scrollTo; jsdom's have none.
    const observer = new ResizeObserver(() => atEnd && el.scrollTo(0, el.scrollHeight));
    el.addEventListener("scroll", noteWhetherAtEnd);
    observer.observe(el);
    return () => (el.removeEventListener("scroll", noteWhetherAtEnd), observer.disconnect());
  }, [showing]);
}
