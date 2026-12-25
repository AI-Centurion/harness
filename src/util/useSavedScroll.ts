import { type RefObject, useEffect, useLayoutEffect, useRef } from "react";
import { isFollowing } from "../follow/session";

// The scroll position of `el`, kept in localStorage under `key` so a reload puts it back: set once per key, on the first
// render where `ready` (its content has loaded). With `follow` (a list that keeps its end in view while `follow` is
// true), a list scrolled to the end saves nothing, so it follows the end again after the reload.
export function useSavedScroll(el: RefObject<HTMLElement | null>, key: string, ready: boolean, follow?: { current: boolean }) {
  const restored = useRef<string | null>(null);
  useLayoutEffect(() => {
    if (!ready || restored.current === key || !el.current) return;
    restored.current = key;
    const top = Number(localStorage.getItem(key));
    if (!top) return;
    el.current.scrollTop = top;
    if (follow) follow.current = false;
  }, [key, ready]);
  useEffect(() => {
    const e = el.current;
    if (!e) return;
    const save = () => {
      // Not before the restore: content loading or swapped for another key's would save a clamped position over it.
      if (restored.current !== key || isFollowing()) return;
      try {
        if (follow && e.scrollHeight - e.scrollTop - e.clientHeight < 8) localStorage.removeItem(key);
        else localStorage.setItem(key, String(e.scrollTop));
      } catch {}
    };
    e.addEventListener("scroll", save, { passive: true });
    return () => e.removeEventListener("scroll", save);
  }, [key]);
}
