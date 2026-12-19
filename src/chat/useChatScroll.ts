import { type RefObject, useEffect, useRef } from "react";
import { scrollToFirstUnread } from "./firstUnread";

// Places a chat's list each time the chat shows (`showing`: its id while it shows, else null): at the first line that
// was unread, else at the end. A new line then takes it to the end. Returns what places it again, for when an image
// loads and makes the list taller.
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
  return place;
}
