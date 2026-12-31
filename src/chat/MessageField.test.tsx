import { fireEvent, render, screen } from "@testing-library/react";
import { useRef, useState } from "react";
import { afterEach, expect, test, vi } from "vitest";
import { MessageField } from "./MessageField";

function Form({ onSend, sendDisabled = false, start = "hello" }: { onSend: () => void; sendDisabled?: boolean; start?: string }) {
  const field = useRef<HTMLTextAreaElement>(null);
  const [text, setText] = useState(start);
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

// jsdom lays nothing out: the text's height is `textHeight` (scrollHeight, with no border), the panel `panelHeight`.
let textHeight = 0;
let panelHeight = 0;
let panelResized = () => {};
afterEach(() => (vi.unstubAllGlobals(), vi.restoreAllMocks()));

function renderInPanel(start: string) {
  vi.spyOn(HTMLTextAreaElement.prototype, "scrollHeight", "get").mockImplementation(() => textHeight);
  vi.stubGlobal(
    "ResizeObserver",
    class {
      constructor(callback: () => void) {
        panelResized = callback;
      }
      observe() {}
      disconnect() {}
    },
  );
  vi.stubGlobal("requestAnimationFrame", (f: () => void) => (f(), 1));
  const view = render(
    <section className="chat">
      <Form onSend={() => {}} start={start} />
    </section>,
  );
  vi.spyOn(view.container.querySelector(".chat")!, "getBoundingClientRect").mockImplementation(() => ({ height: panelHeight }) as DOMRect);
  return view;
}

test("the box is as tall as its text while that is under half the panel, without a scroll bar", () => {
  textHeight = 60;
  panelHeight = 400;
  renderInPanel("");
  fireEvent.change(box(), { target: { value: "three lines" } });
  expect(box().style.height).toBe("60px");
  expect(box().style.overflowY).toBe("hidden");
});

test("past half the panel, the box stops at that height and scrolls", () => {
  textHeight = 300;
  panelHeight = 400;
  renderInPanel("");
  fireEvent.change(box(), { target: { value: "many lines" } });
  expect(box().style.height).toBe("200px");
  expect(box().style.overflowY).toBe("auto");
});

test("the box fits again when the panel changes size", () => {
  textHeight = 300;
  panelHeight = 400;
  renderInPanel("");
  fireEvent.change(box(), { target: { value: "many lines" } });
  panelHeight = 1000;
  panelResized();
  expect(box().style.height).toBe("300px");
  expect(box().style.overflowY).toBe("hidden");
});

test("outside a panel, the box grows with its text without a limit", () => {
  vi.spyOn(HTMLTextAreaElement.prototype, "scrollHeight", "get").mockReturnValue(5000);
  render(<Form onSend={() => {}} />);
  fireEvent.change(box(), { target: { value: "very long" } });
  expect(box().style.height).toBe("5000px");
});

test("other keys type as usual and send nothing", () => {
  const onSend = vi.fn();
  render(<Form onSend={onSend} />);
  expect(fireEvent.keyDown(box(), { key: "a" })).toBe(true);
  expect(onSend).not.toHaveBeenCalled();
});

test("outside a form, Enter adds nothing and sends nothing", () => {
  render(<MessageField field={{ current: null }} aria-label="Message" value="" onChange={() => {}} />);
  expect(fireEvent.keyDown(box(), { key: "Enter" })).toBe(false);
});

test("the box's height takes in its border", () => {
  vi.spyOn(HTMLTextAreaElement.prototype, "offsetHeight", "get").mockReturnValue(30);
  vi.spyOn(HTMLTextAreaElement.prototype, "clientHeight", "get").mockReturnValue(28);
  textHeight = 60;
  panelHeight = 400;
  renderInPanel("");
  fireEvent.change(box(), { target: { value: "three lines" } });
  expect(box().style.height).toBe("62px");
});

test("text exactly half the panel high fits without a scroll bar", () => {
  textHeight = 200;
  panelHeight = 400;
  renderInPanel("");
  fireEvent.change(box(), { target: { value: "many lines" } });
  expect(box().style.height).toBe("200px");
  expect(box().style.overflowY).toBe("hidden");
});
