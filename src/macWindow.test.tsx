// Dragging the Mac window by its top while a dialog is open.
import { afterEach, expect, test, vi } from "vitest";
import { dragWindowByDialogTop } from "./macWindow";

afterEach(() => document.body.replaceChildren());

function press(target: Element, clientY: number) {
  const laterListener = vi.fn();
  const remove = new AbortController();
  document.addEventListener("pointerdown", dragWindowByDialogTop, remove);
  document.addEventListener("pointerdown", laterListener, remove);
  target.dispatchEvent(new MouseEvent("pointerdown", { clientY, bubbles: true }));
  remove.abort();
  return laterListener;
}

test("a dialog drags the window only when pressed at the window's top", () => {
  const dialog = document.body.appendChild(document.createElement("dialog"));
  expect(press(dialog, 3)).not.toHaveBeenCalled();
  expect(dialog.hasAttribute("data-tauri-drag-region")).toBe(true);
  expect(press(dialog, 200)).toHaveBeenCalled();
  expect(dialog.hasAttribute("data-tauri-drag-region")).toBe(false);
});

test("the window's top ends 12 pixels down", () => {
  const dialog = document.body.appendChild(document.createElement("dialog"));
  expect(press(dialog, 11.5)).not.toHaveBeenCalled();
  expect(dialog.hasAttribute("data-tauri-drag-region")).toBe(true);
  expect(press(dialog, 12)).toHaveBeenCalled();
  expect(dialog.hasAttribute("data-tauri-drag-region")).toBe(false);
});

test("a button in a dialog at the window's top does not drag the window", () => {
  const button = document.body.appendChild(document.createElement("dialog")).appendChild(document.createElement("button"));
  press(button, 3);
  expect(document.querySelector("[data-tauri-drag-region]")).toBeNull();
});
