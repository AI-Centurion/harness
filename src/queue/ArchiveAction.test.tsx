import { fireEvent, within } from "@testing-library/react";
import { expect, test } from "vitest";
import { item, li, show } from "./QueueColumn.helpers";

const archive = (id: number) => within(li(id)).getByRole<HTMLButtonElement>("button", { name: /archive/i });

test("Archive on a merged item asks for a second click on the button, then archives without a dialog", () => {
  const { p } = show({ items: [item({ id: 70, state: "review", pr_number: 5, pr_merged: true })] });
  fireEvent.click(archive(70));
  expect(archive(70).textContent).toBe("Confirm archive");
  expect(p.onArchiveNow).not.toHaveBeenCalled();
  fireEvent.click(archive(70));
  expect(p.onArchiveNow).toHaveBeenCalledTimes(1);
  expect(p.onArchive).not.toHaveBeenCalled();
  expect(archive(70).textContent).toBe("Archive");
});

test("a click elsewhere or Escape puts Archive back without archiving an item that has no pull request", () => {
  const { p } = show({ items: [item({ id: 71, state: "review", pr_number: null })] });
  fireEvent.click(archive(71));
  fireEvent.pointerDown(document.body);
  expect(archive(71).textContent).toBe("Archive");
  fireEvent.click(archive(71));
  fireEvent.keyDown(document, { key: "Escape" });
  expect(archive(71).textContent).toBe("Archive");
  expect(p.onArchiveNow).not.toHaveBeenCalled();
});

test("Archive on an item with an open pull request opens the dialog on the first click", () => {
  const { p } = show({ items: [item({ id: 72, state: "review", pr_number: 6, pr_merged: false })] });
  fireEvent.click(archive(72));
  expect(p.onArchive).toHaveBeenCalledTimes(1);
  expect(p.onArchiveNow).not.toHaveBeenCalled();
  expect(archive(72).textContent).toBe("Archive");
});
