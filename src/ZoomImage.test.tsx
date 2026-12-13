import { act, fireEvent, render, screen } from "@testing-library/react";
import { beforeEach, expect, test, vi } from "vitest";
import { ZoomImage } from "./images";

// jsdom has no modal dialogs; close fires `close` as a browser does.
beforeEach(() => {
  HTMLDialogElement.prototype.showModal = function () {
    this.open = true;
  };
  HTMLDialogElement.prototype.close = function () {
    this.open = false;
    this.dispatchEvent(new Event("close"));
  };
});

// A ZoomImage inside another dialog, as in New item and the message box; returns the outer dialog's spies.
function inDialog() {
  const onClose = vi.fn();
  const onCancel = vi.fn();
  render(
    <dialog open onClose={onClose} onCancel={onCancel}>
      <ZoomImage src="data:image/png;base64,x" alt="Image 1" />
    </dialog>,
  );
  fireEvent.click(screen.getByRole("button", { name: "Show image full size" }));
  const zoom = screen.getByRole("dialog", { name: "Image 1" }) as HTMLDialogElement;
  expect(zoom.open).toBe(true);
  return { onClose, onCancel, zoom };
}

test("closing the full-size image with × leaves the dialog around it open", () => {
  const { onClose, zoom } = inDialog();
  act(() => fireEvent.click(screen.getByRole("button", { name: "Close" })));
  expect(zoom.isConnected).toBe(false);
  expect(onClose).not.toHaveBeenCalled();
});

test("closing the full-size image with Escape leaves the dialog around it open", () => {
  const { onClose, onCancel, zoom } = inDialog();
  // A browser fires cancel on the open modal, then closes it unless cancel was stopped.
  act(() => {
    if (fireEvent(zoom, new Event("cancel", { cancelable: true }))) zoom.close();
  });
  expect(zoom.isConnected).toBe(false);
  expect(onCancel).not.toHaveBeenCalled();
  expect(onClose).not.toHaveBeenCalled();
});

test("closing the full-size image with a click beside it leaves the dialog around it open", () => {
  const { onClose, zoom } = inDialog();
  act(() => fireEvent.click(zoom));
  expect(zoom.isConnected).toBe(false);
  expect(onClose).not.toHaveBeenCalled();
});
