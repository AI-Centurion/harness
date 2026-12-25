import { act, fireEvent, render, renderHook, screen } from "@testing-library/react";
import type { FocusEvent } from "react";
import { expect, test } from "vitest";
import { useNotesPopover } from "./useNotesPopover";

// The box as RestartToUpdate draws it, inside a parent that keeps its keys from the rest of the page.
function Box({ hasNotes }: { hasNotes: boolean }) {
  const popover = useNotesPopover(hasNotes);
  return (
    <div onKeyDown={(e) => e.stopPropagation()}>
      <span {...popover.boxProps}>
        <button onClick={popover.toggle}>Upgrade</button>
      </span>
      <output>{popover.open ? "open" : "shut"}</output>
    </div>
  );
}

const shown = () => screen.getByRole("status").textContent;

test("Escape on the box closes the notes and is prevented, even when the key goes no further than the box", () => {
  render(<Box hasNotes />);
  fireEvent.click(screen.getByRole("button", { name: "Upgrade" }));
  expect(shown()).toBe("open");
  // fireEvent answers false when the default was prevented.
  expect(fireEvent.keyDown(screen.getByRole("button", { name: "Upgrade" }), { key: "Escape" })).toBe(false);
  expect(shown()).toBe("shut");
});

test("Escape on the box without notes is left alone", () => {
  render(<Box hasNotes={false} />);
  fireEvent.click(screen.getByRole("button", { name: "Upgrade" }));
  expect(fireEvent.keyDown(screen.getByRole("button", { name: "Upgrade" }), { key: "Escape" })).toBe(true);
  expect(shown()).toBe("open");
});

test("focus leaving a box the page has not drawn closes the notes", () => {
  const { result } = renderHook(() => useNotesPopover(true));
  act(() => result.current.toggle());
  expect(result.current.open).toBe(true);
  act(() => void result.current.boxProps.onBlur({ relatedTarget: null } as FocusEvent));
  expect(result.current.open).toBe(false);
});
