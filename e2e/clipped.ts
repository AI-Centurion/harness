import { type Page } from "@playwright/test";

// Elements under `selectors` that cut off their content: wider content inside a box whose overflow hides it, other
// than text the CSS ends with an ellipsis on purpose, text kept only for screen readers, and the inert content of a
// shut panel, which has no height.
export const clipped = (page: Page, selectors: string[]) =>
  page.evaluate(
    (selectors) =>
      selectors.flatMap((s) =>
        [...document.querySelectorAll<HTMLElement>(`${s} *`)]
          .filter((e) => {
            if (!e.checkVisibility() || e.closest(".sr-only, [inert]") || e.scrollWidth <= e.clientWidth + 1) return false;
            const css = getComputedStyle(e);
            return css.overflowX !== "visible" && css.textOverflow !== "ellipsis";
          })
          .map((e) => `${s} ${e.tagName.toLowerCase()}.${e.className}: ${e.scrollWidth} > ${e.clientWidth} "${e.textContent?.slice(0, 40)}"`),
      ),
    selectors,
  );
