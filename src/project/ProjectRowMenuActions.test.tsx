import { fireEvent, screen } from "@testing-library/react";
import { expect, test } from "vitest";
import { id, project, row, nameButton, trigger, menu, item, settle } from "./ProjectRow.helpers";

test("each menu item closes the menu and does its action", async () => {
  const r = row();
  const pick = (name: string) => {
    fireEvent.click(trigger());
    fireEvent.click(item(name));
    expect(menu()).toBeNull();
  };
  pick("Metrics…");
  expect(r.onMetrics).toHaveBeenCalledTimes(1);
  pick("Project settings…");
  expect(r.onSettings).toHaveBeenCalledTimes(1);
  pick("Delete project…");
  expect(r.onDelete).toHaveBeenCalledTimes(1);
  pick("Archive");
  await settle();
  expect(r.onArchive).toHaveBeenCalledTimes(1);
  expect(document.querySelector(".error")).toBeNull();
});

test("an action's error shows under the row and describes the name", async () => {
  const r = row();
  r.onArchive.mockResolvedValue("Could not archive");
  fireEvent.click(trigger());
  fireEvent.click(item("Archive"));
  await settle();
  const error = screen.getByText("Could not archive");
  expect(error.id).toBe(`row-${id}-error`);
  expect(error.className).toBe("error");
  expect(nameButton().getAttribute("aria-describedby")).toBe(`row-${id}-error`);
  r.onArchive.mockResolvedValue("Archive failed again");
  fireEvent.click(trigger());
  fireEvent.click(item("Archive"));
  await settle();
  expect(screen.getByText("Archive failed again").id).toBe(`row-${id}-error`);
  expect(screen.queryByText("Could not archive")).toBeNull();
});

test("automatic account switching toggles, keeps the menu open and keeps focus on itself", () => {
  const r = row({ project: project({ automatic: true }) });
  fireEvent.click(trigger());
  const toggle = screen.getByRole("menuitemcheckbox", { name: "Automatic account switching" });
  expect(toggle.getAttribute("aria-checked")).toBe("true");
  fireEvent.click(toggle);
  expect(r.onToggleAutomatic).toHaveBeenCalledTimes(1);
  expect(menu()).toBeTruthy();
  expect(document.activeElement).toBe(toggle);
});

test("a row with no command running is not busy, and its menu items are enabled", () => {
  row();
  expect(nameButton().closest("li")!.hasAttribute("aria-busy")).toBe(false);
  fireEvent.click(trigger());
  expect(menu()!.hasAttribute("aria-busy")).toBe(false);
  expect(screen.getAllByRole("menuitem").some((b) => b.hasAttribute("aria-disabled"))).toBe(false);
  expect(screen.getByRole("menuitemcheckbox").hasAttribute("aria-disabled")).toBe(false);
});

test("while a command runs on the project, the row is busy and its menu items do nothing, keeping the menu open and focus put", () => {
  const r = row({ busy: true });
  expect(nameButton().closest("li")!.getAttribute("aria-busy")).toBe("true");
  fireEvent.click(trigger());
  expect(menu()!.getAttribute("aria-busy")).toBe("true");
  expect(screen.getAllByRole("menuitem").every((b) => b.getAttribute("aria-disabled") === "true")).toBe(true);
  fireEvent.click(item("Project settings…"));
  expect(r.onSettings).not.toHaveBeenCalled();
  expect(menu()).toBeTruthy();
  const toggle = screen.getByRole("menuitemcheckbox", { name: "Automatic account switching" });
  expect(toggle.getAttribute("aria-disabled")).toBe("true");
  fireEvent.click(toggle);
  expect(r.onToggleAutomatic).not.toHaveBeenCalled();
  expect(menu()).toBeTruthy();
  expect(document.activeElement).toBe(toggle);
  // The arrow keys still move through the items.
  fireEvent.keyDown(toggle, { key: "Home" });
  expect(document.activeElement).toBe(item("Metrics…"));
});

test("the backdrop swallows a press and closes the menu on a click or right click, focusing the actions button", () => {
  const r = row();
  fireEvent.click(trigger());
  const backdrop = () => document.querySelector(".menu-backdrop")!;
  const outer = Object.values(r.outside);
  outer.forEach((f) => f.mockClear());
  expect(fireEvent.mouseDown(backdrop())).toBe(false);
  expect(menu()).toBeTruthy();
  fireEvent.click(backdrop());
  expect(menu()).toBeNull();
  expect(document.activeElement).toBe(trigger());
  outer.forEach((f) => expect(f).not.toHaveBeenCalled());
  fireEvent.click(trigger());
  outer.forEach((f) => f.mockClear());
  expect(fireEvent.contextMenu(backdrop())).toBe(false);
  expect(menu()).toBeNull();
  expect(document.querySelector(".menu-backdrop")).toBeNull();
  expect(document.activeElement).toBe(trigger());
  outer.forEach((f) => expect(f).not.toHaveBeenCalled());
});

test("a press in the menu keeps focus; focus leaving the menu closes it, moving inside it does not", () => {
  row();
  fireEvent.click(trigger());
  expect(fireEvent.mouseDown(item("Metrics…"))).toBe(false);
  fireEvent.blur(item("Metrics…"), { relatedTarget: item("Project settings…") });
  expect(menu()).toBeTruthy();
  fireEvent.blur(item("Metrics…"), { relatedTarget: nameButton() });
  expect(menu()).toBeNull();
  fireEvent.click(trigger());
  fireEvent.blur(item("Metrics…"), { relatedTarget: null });
  expect(menu()).toBeNull();
});
