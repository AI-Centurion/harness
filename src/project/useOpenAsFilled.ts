import { useEffect, useLayoutEffect, useRef } from "react";
import { openedAsFilled, openFilledGroup } from "../util";

const OPEN_MS = 350;
// Between the starts of groups that open together.
const STAGGER_MS = 90;
// An opening older than this is not played again when the group mounts anew, as when its project is expanded.
const FRESH_MS = 1000;

// Opens group `text` of `project` while it is shut and its `count` of rows goes from none to some as the project fills
// (groupsOpenAsTheyFill.ts). Gives the opening of a group that opened that way, and the ref of the element holding its
// heading and rows, whose height and opacity grow from nothing, after the groups that opened just before it.
export function useOpenAsFilled(project: string, text: string, count: number | undefined, shut: boolean) {
  const before = useRef<number | undefined>(undefined);
  useEffect(() => {
    if (shut && !before.current && count) openFilledGroup(project, text);
    before.current = count;
  }, [project, text, count, shut]);
  const opened = shut ? undefined : openedAsFilled.get(`${project}/${text}`);
  const holder = useRef<HTMLDivElement>(null);
  useLayoutEffect(() => {
    const el = holder.current;
    if (!el?.animate || !opened || Date.now() - opened.at > FRESH_MS || matchMedia("(prefers-reduced-motion: reduce)").matches) return;
    el.style.overflow = "hidden";
    const height = `${el.scrollHeight}px`;
    const animation = el.animate([{ height: "0px", opacity: 0 }, { height, opacity: 1 }], { duration: OPEN_MS, delay: opened.place * STAGGER_MS, easing: "ease-out", fill: "backwards" });
    animation.finished.then(() => el.style.removeProperty("overflow"), () => {});
    return () => animation.cancel();
  }, [opened]);
  return { opened, holder };
}
