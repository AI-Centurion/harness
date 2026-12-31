import { type ComponentPropsWithoutRef, type KeyboardEvent, type RefObject, useLayoutEffect } from "react";

type MessageFieldProps = Omit<ComponentPropsWithoutRef<"textarea">, "value" | "rows"> & { field: RefObject<HTMLTextAreaElement | null>; value: string };

// The text box of a `.chat-send` form, in the Collaborate panel: one line when empty, growing with its text until it is
// half the panel's height, then scrolling. Enter sends the form, unless Send is disabled or an input method is
// composing; Shift+Enter starts a new line.
export function MessageField({ field, value, onKeyDown, ...props }: MessageFieldProps) {
  // The textarea below holds `field`, so it is set in these effects.
  useLayoutEffect(() => fitToText(field.current!), [value]);
  useLayoutEffect(() => {
    const box = field.current!;
    const panel = box.closest(".chat");
    if (!panel) return;
    // A frame later, as a folding panel takes its height from what is in it, the box among them.
    let frame = 0;
    const observer = new ResizeObserver(() => (cancelAnimationFrame(frame), (frame = requestAnimationFrame(() => fitToText(box)))));
    observer.observe(panel);
    return () => (cancelAnimationFrame(frame), observer.disconnect());
  }, []);
  const sendOnEnter = (e: KeyboardEvent<HTMLTextAreaElement>) => {
    onKeyDown?.(e);
    if (e.defaultPrevented || e.key !== "Enter" || e.shiftKey || e.nativeEvent.isComposing) return;
    e.preventDefault();
    const send = e.currentTarget.form?.querySelector<HTMLButtonElement>("button:last-child");
    if (send && !send.disabled) e.currentTarget.form?.requestSubmit(send);
  };
  return <textarea ref={field} rows={1} value={value} onKeyDown={sendOnEnter} {...props} />;
}

// Sets `box` as tall as its text, up to half the height of the Collaborate panel around it; past that it scrolls.
function fitToText(box: HTMLTextAreaElement) {
  const panel = box.closest(".chat");
  const tallest = panel ? panel.getBoundingClientRect().height / 2 : Infinity;
  box.style.height = "auto";
  const textHeight = box.scrollHeight + box.offsetHeight - box.clientHeight;
  box.style.height = `${Math.min(textHeight, tallest)}px`;
  box.style.overflowY = textHeight > tallest ? "auto" : "hidden";
}
