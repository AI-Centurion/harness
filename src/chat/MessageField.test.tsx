import { fireEvent, render, screen } from "@testing-library/react";
import { useRef, useState } from "react";
import { expect, test, vi } from "vitest";
import { MessageField } from "./MessageField";

function Form({ onSend, sendDisabled = false }: { onSend: () => void; sendDisabled?: boolean }) {
  const field = useRef<HTMLTextAreaElement>(null);
  const [text, setText] = useState("hello");
  return (
    <form onSubmit={(e) => (e.preventDefault(), onSend())}>
      <MessageField field={field} aria-label="Message" value={text} onChange={(e) => setText(e.target.value)} />
      <button disabled={sendDisabled}>Send</button>
    </form>
  );
}

const box = () => screen.getByRole("textbox", { name: "Message" }) as HTMLTextAreaElement;

test("Enter sends the form, and is kept from adding a new line", () => {
  const onSend = vi.fn();
  render(<Form onSend={onSend} />);
  expect(fireEvent.keyDown(box(), { key: "Enter" })).toBe(false);
  expect(onSend).toHaveBeenCalledOnce();
});

test("Shift+Enter adds a new line instead of sending", () => {
  const onSend = vi.fn();
  render(<Form onSend={onSend} />);
  expect(fireEvent.keyDown(box(), { key: "Enter", shiftKey: true })).toBe(true);
  expect(onSend).not.toHaveBeenCalled();
});

test("Enter does not send while an input method is composing", () => {
  const onSend = vi.fn();
  render(<Form onSend={onSend} />);
  fireEvent.keyDown(box(), { key: "Enter", isComposing: true });
  expect(onSend).not.toHaveBeenCalled();
});

test("Enter does not send while Send is disabled", () => {
  const onSend = vi.fn();
  render(<Form onSend={onSend} sendDisabled />);
  fireEvent.keyDown(box(), { key: "Enter" });
  expect(onSend).not.toHaveBeenCalled();
});

test("the box starts one line high and is a textarea, so long text wraps", () => {
  render(<Form onSend={() => {}} />);
  expect(box().tagName).toBe("TEXTAREA");
  expect(box().rows).toBe(1);
});
