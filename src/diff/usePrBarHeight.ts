import { useLayoutEffect, useRef } from "react";

// Writes the height of the pinned title and buttons to `--pr-bar-height` on the page, which the file headings sit below;
// the buttons wrap in a narrow window, so the height changes.
export function usePrBarHeight() {
  const bar = useRef<HTMLDivElement>(null);
  useLayoutEffect(() => {
    const el = bar.current!;
    const page = el.closest<HTMLElement>(".diff")!;
    const measure = () => page.style.setProperty("--pr-bar-height", `${el.offsetHeight}px`);
    measure();
    const resize = new ResizeObserver(measure);
    resize.observe(el);
    return () => resize.disconnect();
  }, []);
  return bar;
}
