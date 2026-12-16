import { useEffect, useRef, type RefObject } from "react";

// A new step's title takes focus, so a screen reader reads the step and its title.
export function useFocusOnChange(value: unknown, target: RefObject<HTMLElement | null>) {
  const first = useRef(true);
  useEffect(() => {
    if (first.current) first.current = false;
    else target.current?.focus();
  }, [value]);
}
