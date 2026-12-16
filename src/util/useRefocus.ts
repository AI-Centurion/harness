import { useRef } from "react";

export function useRefocus() {
  const armed = useRef(false);
  return {
    arm: () => {
      armed.current = true;
    },
    ref: (el: HTMLElement | null) => {
      if (el && armed.current) {
        armed.current = false;
        // Only when focus was lost with the closed field, not when a click moved it somewhere else.
        if (!document.activeElement || document.activeElement === document.body) el.focus();
      }
    },
  };
}
