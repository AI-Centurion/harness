import { fireEvent, screen } from "@testing-library/react";
import { expect, test } from "vitest";
import { type Row } from "../util";
import { n, id, project, session, row, nameButton, settle, ariaLabels } from "./ProjectRow.helpers";

test("the name shows no counts or marks when nothing waits", () => {
  row();
  expect(nameButton().textContent).toBe("Proj");
  expect(ariaLabels(nameButton())).toEqual([]);
  expect(nameButton().getAttribute("aria-current")).toBeNull();
  expect(nameButton().getAttribute("aria-expanded")).toBeNull();
  expect(nameButton().getAttribute("aria-describedby")).toBeNull();
  expect(document.querySelector("li.row")!.className).toBe("row");
  expect(document.querySelector("li.row")!.getAttribute("data-id")).toBe(id);
  expect(document.querySelector(".usage-bars")).toBeNull();
  expect(document.querySelector(".slide")).toBeNull();
  expect(document.querySelector("p")).toBeNull();
});

test("the name carries the waiting, unread and queue counts, the production mark and the account tag", () => {
  row({
    waiting: { questions: 2, clarifyItems: 0, prs: 1, blocked: false },
    unread: new Set(["a", "b"]),
    project: project({ queue: 3 }),
    productionQuality: true,
    accountTag: ["W", "will@example.com"],
  });
  const waiting = nameButton().querySelector(".waiting:not(.unread)")!;
  expect(waiting.textContent).toBe("3");
  expect(waiting.getAttribute("aria-label")).toBe("3 things waiting for you: 2 questions, 1 pull request ready to merge");
  expect(waiting.getAttribute("title")).toBe(waiting.getAttribute("aria-label"));
  const unread = nameButton().querySelector(".waiting.unread")!;
  expect(unread.textContent).toBe("2");
  expect(unread.getAttribute("aria-label")).toBe("2 things you have not opened");
  expect(unread.getAttribute("title")).toBe("2 things you have not opened");
  const queue = nameButton().querySelector(".queue-count")!;
  expect(queue.textContent).toBe("3");
  expect(queue.getAttribute("aria-label")).toBe("3 items are waiting in the queue");
  expect(queue.getAttribute("title")).toBe("3 items are waiting in the queue");
  expect(nameButton().querySelector(".fable")!.getAttribute("aria-label")).toBe("Production quality");
  const tag = nameButton().querySelector(".account-tag")!;
  expect(tag.textContent).toBe("W");
  expect(tag.getAttribute("title")).toBe("will@example.com");
  expect(nameButton().textContent).toBe("Proj323💪W");
});

test("one waiting question, one queued item, and more than nine unread things", () => {
  row({ waiting: { questions: 1, clarifyItems: 0, prs: 0, blocked: false }, unread: new Set(["1", "2", "3", "4", "5", "6", "7", "8", "9", "10"]), project: project({ queue: 1 }) });
  expect(nameButton().querySelector(".waiting:not(.unread)")!.getAttribute("aria-label")).toBe("1 thing waiting for you: 1 question");
  const unread = nameButton().querySelector(".waiting.unread")!;
  expect(unread.textContent).toBe("9+");
  expect(unread.getAttribute("aria-label")).toBe("10 things you have not opened");
  expect(nameButton().querySelector(".queue-count")!.getAttribute("aria-label")).toBe("1 item is waiting in the queue");
});

test("nine unread things show as 9", () => {
  row({ unread: new Set(["1", "2", "3", "4", "5", "6", "7", "8", "9"]) });
  expect(nameButton().querySelector(".waiting.unread")!.textContent).toBe("9");
});

test("pull requests alone make the waiting count", () => {
  row({ waiting: { questions: 0, clarifyItems: 0, prs: 2, blocked: false } });
  expect(nameButton().querySelector(".waiting")!.getAttribute("aria-label")).toBe("2 things waiting for you: 2 pull requests ready to merge");
});

test("a click on another project's name selects it", () => {
  const r = row();
  fireEvent.click(nameButton());
  expect(r.onSelect).toHaveBeenCalledTimes(1);
});

test("a click on the open project's name folds its list away and back; opening it again unfolds it", () => {
  const rows: Row[] = [{ key: "s", session: session(), tmux: null, cwds: [`/t${n}/r`] }];
  const r = row({ selected: true, rows });
  const slide = () => document.querySelector(".slide")!;
  expect(nameButton().getAttribute("aria-current")).toBe("true");
  expect(nameButton().getAttribute("aria-expanded")).toBe("true");
  expect(slide().getAttribute("data-open")).toBe("true");
  fireEvent.click(nameButton());
  expect(r.onSelect).not.toHaveBeenCalled();
  expect(nameButton().getAttribute("aria-expanded")).toBe("false");
  expect(slide().getAttribute("data-open")).toBe("false");
  expect(slide().hasAttribute("inert")).toBe(true);
  fireEvent.click(nameButton());
  expect(nameButton().getAttribute("aria-expanded")).toBe("true");
  fireEvent.click(nameButton());
  r.rerender({ selected: false });
  expect(nameButton().getAttribute("aria-expanded")).toBeNull();
  expect(slide().getAttribute("data-open")).toBe("false");
  r.rerender({ selected: true });
  expect(nameButton().getAttribute("aria-expanded")).toBe("true");
});

test("the open project with no rows says nothing about being expanded", () => {
  row({ selected: true });
  expect(nameButton().getAttribute("aria-expanded")).toBeNull();
});

test("a double click renames; Enter saves and the name comes back focused", async () => {
  const r = row();
  fireEvent.doubleClick(nameButton());
  const input = screen.getByRole("textbox", { name: "Project name" }) as HTMLInputElement;
  expect(input.id).toBe(`rename-${id}`);
  expect(input.value).toBe("Proj");
  fireEvent.change(input, { target: { value: "New" } });
  input.blur();
  document.body.focus();
  fireEvent.keyDown(input, { key: "Enter" });
  await settle();
  expect(r.onRename).toHaveBeenCalledWith("New");
  expect(screen.queryByRole("textbox")).toBeNull();
  expect(document.activeElement).toBe(nameButton());
});

test("a rename the back end refuses keeps the field open with its error", async () => {
  const r = row();
  r.onRename.mockResolvedValue("Taken");
  fireEvent.keyDown(nameButton(), { key: "F2" });
  const input = screen.getByRole("textbox", { name: "Project name" });
  fireEvent.change(input, { target: { value: "New" } });
  fireEvent.keyDown(input, { key: "Enter" });
  await settle();
  expect(screen.getByRole("textbox", { name: "Project name" })).toBeTruthy();
  expect(screen.getByText("Taken")).toBeTruthy();
});

test("F2 on the name renames, its default prevented; Escape cancels; other keys do nothing", () => {
  const r = row();
  expect(fireEvent.keyDown(nameButton(), { key: "F3" })).toBe(true);
  expect(screen.queryByRole("textbox")).toBeNull();
  expect(fireEvent.keyDown(nameButton(), { key: "F2" })).toBe(false);
  const input = screen.getByRole("textbox", { name: "Project name" });
  fireEvent.keyDown(input, { key: "Escape" });
  expect(screen.queryByRole("textbox")).toBeNull();
  expect(r.onRename).not.toHaveBeenCalled();
  expect(nameButton().textContent).toBe("Proj");
});
