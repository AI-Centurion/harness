// Dragging the Mac window by its top while a dialog is open.
import { afterEach, expect, test } from "vitest";
import { dragWindowByDialogTop } from "./macWindow";

afterEach(() => document.body.replaceChildren());

function press(target: Element, clientY: number) {
  target.addEventListener("pointerdown", (e) => dragWindowByDialogTop(e as PointerEvent), { once: true });
  target.dispatchEvent(new MouseEvent("pointerdown", { clientY }));
}

test("a dialog drags the window only when pressed at the window's top", () => {
  const dialog = document.body.appendChild(document.createElement("dialog"));
  press(dialog, 3);
  expect(dialog.hasAttribute("data-tauri-drag-region")).toBe(true);
  press(dialog, 200);
  expect(dialog.hasAttribute("data-tauri-drag-region")).toBe(false);
});

test("a button in a dialog at the window's top does not drag the window", () => {
  const button = document.body.appendChild(document.createElement("dialog")).appendChild(document.createElement("button"));
  press(button, 3);
  expect(document.querySelector("[data-tauri-drag-region]")).toBeNull();
});
