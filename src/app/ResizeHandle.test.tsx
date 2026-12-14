// The drag handle between panes (ResizeHandle.tsx): the size it gives for each side, from the pointer and from keys.
import { fireEvent, render, screen } from "@testing-library/react";
import { expect, test, vi } from "vitest";
import { ResizeHandle } from "./ResizeHandle";

function handle(side: "left" | "right" | "bottom", value = 300, floor?: number) {
  const set = vi.fn();
  const done = vi.fn();
  const { unmount } = render(<ResizeHandle label="Size" side={side} value={value} min={100} max={600} floor={floor} set={set} done={done} />);
  const el = screen.getByRole("separator", { name: "Size" });
  let captured = false;
  el.setPointerCapture = () => void (captured = true);
  el.hasPointerCapture = () => captured;
  return { el, set, done, unmount };
}

test("each side sizes its pane from the pointer's distance to that side's window edge, kept within bounds", () => {
  for (const [side, x, y, size] of [
    ["left", 250, 0, 250],
    ["right", innerWidth - 220, 0, 220],
    ["bottom", 0, innerHeight - 340, 340],
    ["bottom", 0, innerHeight - 10, 100],
  ] as const) {
    const { el, set, done, unmount } = handle(side);
    fireEvent.pointerMove(el, { clientX: x, clientY: y });
    expect(set).not.toHaveBeenCalled();
    fireEvent.pointerDown(el, { pointerId: 1 });
    expect(document.body.classList.contains("resizing")).toBe(true);
    fireEvent.pointerMove(el, { clientX: x, clientY: y });
    expect(set).toHaveBeenCalledWith(size);
    fireEvent.lostPointerCapture(el);
    expect(document.body.classList.contains("resizing")).toBe(false);
    expect(done).toHaveBeenCalled();
    unmount();
  }
});

test("arrow keys step the pane along the handle's own axis", () => {
  const bottom = handle("bottom");
  expect(bottom.el.getAttribute("aria-orientation")).toBe("horizontal");
  fireEvent.keyDown(bottom.el, { key: "ArrowUp" });
  expect(bottom.set).toHaveBeenLastCalledWith(310);
  fireEvent.keyDown(bottom.el, { key: "ArrowDown" });
  expect(bottom.set).toHaveBeenLastCalledWith(290);
  fireEvent.keyDown(bottom.el, { key: "ArrowRight" });
  expect(bottom.set).toHaveBeenCalledTimes(2);
  expect(bottom.done).toHaveBeenCalledTimes(2);
  bottom.unmount();
  const right = handle("right");
  expect(right.el.getAttribute("aria-orientation")).toBe("vertical");
  fireEvent.keyDown(right.el, { key: "ArrowLeft" });
  expect(right.set).toHaveBeenLastCalledWith(310);
  right.unmount();
  const left = handle("left", 105, 110);
  fireEvent.keyDown(left.el, { key: "ArrowRight" });
  expect(left.set).toHaveBeenLastCalledWith(115);
  fireEvent.keyDown(left.el, { key: "ArrowLeft" });
  expect(left.set).toHaveBeenLastCalledWith(0);
});
