import { fireEvent, screen } from "@testing-library/react";
import { expect, test, vi } from "vitest";
import { show, btn } from "./QueueColumn.helpers";

// --- the limit in a narrow queue ---

// Stubs ResizeObserver so the Working heading reports `width` as soon as it is observed.
function stubWidth(width: number) {
  const disconnect = vi.fn();
  class Stub {
    constructor(private cb: (entries: { contentRect: { width: number } }[]) => void) {}
    observe = () => this.cb([{ contentRect: { width } }]);
    disconnect = disconnect;
  }
  vi.stubGlobal("ResizeObserver", Stub);
  return disconnect;
}

const limitName = { name: /^Work in Progress Limit/ };

test("in a narrow queue the working limit is a hamburger that opens a menu holding the select", () => {
  stubWidth(250);
  const { p } = show({ limit: [2, 4] });
  expect(screen.queryByRole("combobox", limitName)).toBeNull();
  const button = btn("Work in Progress Limit");
  expect(button.title).toBe("Work in Progress Limit: 2");
  expect(button.getAttribute("aria-expanded")).toBe("false");
  fireEvent.click(button);
  expect(button.getAttribute("aria-expanded")).toBe("true");
  fireEvent.change(screen.getByRole("combobox", limitName), { target: { value: "3" } });
  expect(p.call).toHaveBeenCalledWith("set_queue_working_limit", { project: p.project, n: 3 });
  expect(screen.queryByRole("combobox", limitName)).toBeNull();
  expect(button.getAttribute("aria-expanded")).toBe("false");
});

test("the narrow working limit menu closes on Escape and on a press outside, and the button toggles it", () => {
  stubWidth(250);
  show({ limit: [2, 4] });
  const button = btn("Work in Progress Limit");
  fireEvent.click(button);
  fireEvent.click(button);
  expect(screen.queryByRole("combobox", limitName)).toBeNull();
  fireEvent.click(button);
  fireEvent.keyDown(document, { key: "Escape" });
  expect(screen.queryByRole("combobox", limitName)).toBeNull();
  fireEvent.click(button);
  fireEvent.pointerDown(screen.getByRole("combobox", limitName));
  expect(screen.getByRole("combobox", limitName)).toBeTruthy();
  fireEvent.pointerDown(document.body);
  expect(screen.queryByRole("combobox", limitName)).toBeNull();
});

test("the working limit is the select again when the queue widens, and the observer is released on unmount", () => {
  const disconnect = stubWidth(300);
  const { unmount } = show({ limit: [2, 4] });
  expect(screen.getByRole("combobox", limitName)).toBeTruthy();
  expect(screen.queryByRole("button", limitName)).toBeNull();
  unmount();
  expect(disconnect).toHaveBeenCalled();
});
