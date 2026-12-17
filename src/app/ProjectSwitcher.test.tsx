import { beforeEach, expect, test, vi } from "vitest";
import { fireEvent, render, screen } from "@testing-library/react";
import { matchProjects, ProjectSwitcher } from "./ProjectSwitcher";
import { project } from "./App.helpers";

const PROJECTS = [project("p1", "Alpha"), project("p2", "Beta"), project("p3", "Gamma"), project("p4", "Alphabet Soup")];

beforeEach(() => {
  // jsdom has no modal dialogs; close fires `close` as a browser does.
  HTMLDialogElement.prototype.showModal = function () {
    this.open = true;
  };
  HTMLDialogElement.prototype.close = function () {
    this.open = false;
    this.dispatchEvent(new Event("close"));
  };
});

const COUNTS: Record<string, { actions: number; unread: number }> = {};
const counts = (p: { id: string }) => COUNTS[p.id] ?? { actions: 0, unread: 0 };
const names = (query: string, current: string | null = null) => matchProjects(PROJECTS, query, current, counts).map((p) => p.name);
const box = () => screen.getByLabelText("Project name");
const rows = () => screen.getAllByRole("option").map((r) => r.textContent);
const selected = () => screen.getAllByRole("option").find((r) => r.getAttribute("aria-selected") === "true")?.textContent;
const open = (current: string | null = null) => {
  const onPick = vi.fn();
  const onClose = vi.fn();
  render(<ProjectSwitcher projects={PROJECTS} currentId={current} counts={counts} onPick={onPick} onClose={onClose} />);
  return { onPick, onClose };
};

test("matches the letters of the query in order, ignoring case", () => {
  expect(names("")).toEqual(["Alpha", "Beta", "Gamma", "Alphabet Soup"]);
  expect(names("GA")).toEqual(["Gamma"]);
  expect(names("aa")).toEqual(["Alpha", "Gamma", "Alphabet Soup"]);
  expect(names("ps")).toEqual(["Alphabet Soup"]);
  expect(names("zz")).toEqual([]);
  expect(names("  be  ")).toEqual(["Beta", "Alphabet Soup"]);
});

test("names that start with the query come first, then the rest in the sidebar's order", () => {
  expect(names("a")).toEqual(["Alpha", "Alphabet Soup", "Beta", "Gamma"]);
  expect(names("be")).toEqual(["Beta", "Alphabet Soup"]);
});

test("the open project comes last", () => {
  expect(names("", "p1")).toEqual(["Beta", "Gamma", "Alphabet Soup", "Alpha"]);
  expect(names("alpha", "p1")).toEqual(["Alphabet Soup", "Alpha"]);
});

test("opens with the box focused and the first project highlighted", () => {
  open();
  expect(document.activeElement).toBe(box());
  expect(selected()).toBe("Alpha");
});

test("typing filters the list and highlights its first row; no match says so", () => {
  open();
  fireEvent.change(box(), { target: { value: "ga" } });
  expect(rows()).toEqual(["Gamma"]);
  fireEvent.change(box(), { target: { value: "zz" } });
  expect(screen.getByText("No project matches")).toBeTruthy();
  expect(screen.queryAllByRole("option")).toEqual([]);
});

test("the arrow keys move the highlight and wrap at both ends", () => {
  open();
  fireEvent.keyDown(box(), { key: "ArrowDown" });
  expect(selected()).toBe("Beta");
  fireEvent.keyDown(box(), { key: "ArrowUp" });
  fireEvent.keyDown(box(), { key: "ArrowUp" });
  expect(selected()).toBe("Alphabet Soup");
  fireEvent.keyDown(box(), { key: "ArrowDown" });
  expect(selected()).toBe("Alpha");
});

test("the arrow keys do nothing when no project matches", () => {
  open();
  fireEvent.change(box(), { target: { value: "zz" } });
  fireEvent.keyDown(box(), { key: "ArrowDown" });
  expect(screen.getByText("No project matches")).toBeTruthy();
});

test("Enter opens the highlighted project and closes the box", () => {
  const { onPick, onClose } = open();
  fireEvent.keyDown(box(), { key: "ArrowDown" });
  fireEvent.keyDown(box(), { key: "Enter" });
  expect(onPick).toHaveBeenCalledWith("p2");
  expect(onClose).toHaveBeenCalled();
});

test("Enter with no match opens nothing, and other keys do nothing", () => {
  const { onPick, onClose } = open();
  fireEvent.change(box(), { target: { value: "zz" } });
  fireEvent.keyDown(box(), { key: "Enter" });
  fireEvent.keyDown(box(), { key: "x" });
  expect(onPick).not.toHaveBeenCalled();
  expect(onClose).not.toHaveBeenCalled();
});

test("clicking a row opens that project", () => {
  const { onPick, onClose } = open();
  fireEvent.click(screen.getByText("Gamma"));
  expect(onPick).toHaveBeenCalledWith("p3");
  expect(onClose).toHaveBeenCalled();
});

test("pointing at a row highlights it", () => {
  open();
  fireEvent.mouseMove(screen.getByText("Beta"));
  expect(selected()).toBe("Beta");
});

test("Escape closes the box without opening a project", () => {
  const { onPick, onClose } = open();
  const dialog = document.querySelector("dialog")!;
  dialog.close();
  expect(onClose).toHaveBeenCalled();
  expect(onPick).not.toHaveBeenCalled();
});

test("a click outside the box closes it; a click inside does not", () => {
  const { onClose } = open();
  fireEvent.click(box());
  expect(onClose).not.toHaveBeenCalled();
  fireEvent.click(document.querySelector("dialog")!);
  expect(onClose).toHaveBeenCalled();
});

test("projects with action items come first, most first, then those with unread items, then the rest", () => {
  COUNTS.p2 = { actions: 1, unread: 0 };
  COUNTS.p3 = { actions: 3, unread: 0 };
  COUNTS.p4 = { actions: 0, unread: 2 };
  expect(names("")).toEqual(["Gamma", "Beta", "Alphabet Soup", "Alpha"]);
  expect(names("a")).toEqual(["Alphabet Soup", "Alpha", "Gamma", "Beta"]);
  expect(names("", "p3")).toEqual(["Beta", "Alphabet Soup", "Alpha", "Gamma"]);
  for (const id of Object.keys(COUNTS)) delete COUNTS[id];
});

test("each row shows its actions and unread counts only when above zero", () => {
  COUNTS.p1 = { actions: 2, unread: 5 };
  COUNTS.p2 = { actions: 0, unread: 1 };
  open();
  expect(rows()).toEqual(["Alpha25", "Beta1", "Gamma", "Alphabet Soup"]);
  for (const id of Object.keys(COUNTS)) delete COUNTS[id];
});
