import { type ComponentPropsWithoutRef, type KeyboardEvent, type RefObject, useLayoutEffect } from "react";

type MessageFieldProps = Omit<ComponentPropsWithoutRef<"textarea">, "value" | "rows"> & { field: RefObject<HTMLTextAreaElement | null>; value: string };

// The text box of a `.chat-send` form, in the Collaborate panel: one line when empty, growing with its text until it is
// half the panel's height, then scrolling. Enter sends the form, unless Send is disabled or an input method is
// composing; Shift+Enter starts a new line.
export function MessageField({ field, value, onKeyDown, ...props }: MessageFieldProps) {
  useLayoutEffect(() => {
    const box = field.current;
    if (box) fitToText(box);
  }, [value]);
  useLayoutEffect(() => {
    const box = field.current;
    const panel = box?.closest(".chat");
    if (!box || !panel) return;
    const o = new ResizeObserver(() => fitToText(box));
    o.observe(panel);
    return () => o.disconnect();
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
  const most = panel ? panel.getBoundingClientRect().height / 2 : Infinity;
  box.style.height = "auto";
  const full = box.scrollHeight + box.offsetHeight - box.clientHeight;
  box.style.height = `${Math.min(full, most)}px`;
  box.style.overflowY = full > most ? "auto" : "hidden";
}
