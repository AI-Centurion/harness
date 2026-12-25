import { expect, test } from "vitest";
import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import App from "../App";
import { project, pr, item, serve, select } from "./App.helpers";

test("opening a pull request and then an agent highlights only the row that is open", async () => {
  serve({ projects: [project("p1", "Alpha")], queue: [item(7, "p1", { worker_pane: "%7" })], listed: true, more: { pull_requests: () => [pr(5)], save_collapsed_groups: () => null, save_seen: () => null } });
  select("p1");
  render(<App />);
  const current = () => document.querySelectorAll("aside button.line[aria-current='true'], aside button.item[aria-current='true']");
  const rowButton = (label: RegExp) => screen.getAllByText(label).map((e) => e.closest("button")).find((b) => b?.closest("aside"))!;
  fireEvent.click(await waitFor(() => rowButton(/item 7/)));
  await waitFor(() => expect(rowButton(/item 7/).getAttribute("aria-current")).toBe("true"));
  fireEvent.click(rowButton(/#5/));
  await waitFor(() => expect(rowButton(/#5/).getAttribute("aria-current")).toBe("true"));
  fireEvent.click(rowButton(/item 7/));
  await waitFor(() => expect(rowButton(/item 7/).getAttribute("aria-current")).toBe("true"));
  expect(rowButton(/#5/).getAttribute("aria-current")).toBeNull();
  expect(current()).toHaveLength(1);
  fireEvent.click(rowButton(/#5/));
  await waitFor(() => expect(rowButton(/#5/).getAttribute("aria-current")).toBe("true"));
  expect(rowButton(/item 7/).getAttribute("aria-current")).toBeNull();
  expect(current()).toHaveLength(1);
});

test("opening a queue item while a pull request is open clears the pull request's highlight", async () => {
  serve({ projects: [project("p1", "Alpha")], queue: [item(8, "p1", { state: "queued", agent_working: false })], listed: true, more: { pull_requests: () => [pr(5)], save_collapsed_groups: () => null, save_seen: () => null } });
  select("p1");
  render(<App />);
  const prRow = () => screen.getAllByText(/#5/).map((e) => e.closest("button")).find((b) => b?.closest("aside"))!;
  fireEvent.click(await waitFor(() => prRow()));
  await waitFor(() => expect(prRow().getAttribute("aria-current")).toBe("true"));
  fireEvent.click(document.querySelector<HTMLElement>("li[data-id='8'] .queue-title")!);
  await waitFor(() => expect(prRow().getAttribute("aria-current")).toBeNull());
  expect(document.querySelector("li[data-id='8']")!.className).toMatch(/open/);
});

// Opens pull request #5 from the sidebar, then ticket `id` from the queue.
async function openPrThenTicket(id: number) {
  const prRow = () => screen.getAllByText(/#5/).map((e) => e.closest("button")).find((b) => b?.closest("aside"))!;
  fireEvent.click(await waitFor(() => prRow()));
  await waitFor(() => expect(prRow().getAttribute("aria-current")).toBe("true"));
  fireEvent.click(document.querySelector<HTMLElement>(`li[data-id='${id}'] .queue-title`)!);
  await waitFor(() => expect(prRow().getAttribute("aria-current")).toBeNull());
}

const currentRows = () => [...document.querySelectorAll("aside button.line[aria-current='true'], aside button.item[aria-current='true']")];

test("opening a ticket whose only sidebar row is its pull request highlights that pull request", async () => {
  // A ticket sent back to the queue keeps its pull request; its card opens the ticket, not the pull request.
  const ticket = item(8, "p1", { state: "queued", agent_working: false, pr_number: 6, pr_url: "https://github.com/o/r/pull/6", pr_folder: "/p1" });
  serve({ projects: [project("p1", "Alpha")], queue: [ticket], listed: true, more: { pull_requests: () => [pr(5), pr(6)], save_collapsed_groups: () => null, save_seen: () => null } });
  select("p1");
  render(<App />);
  await openPrThenTicket(8);
  await waitFor(() => expect(currentRows().map((b) => b.textContent)).toEqual([expect.stringMatching(/#6/)]));
});

test("opening a clarify ticket highlights the conversation that asks its questions", async () => {
  const ticket = item(9, "p1", { state: "clarify", agent_working: false });
  const talk = item(10, "p1", { state: "talking", parent_id: 9, spawn_kind: "clarify", worker_pane: "%10" });
  serve({ projects: [project("p1", "Alpha")], queue: [ticket, talk], listed: true, more: { pull_requests: () => [pr(5)], save_collapsed_groups: () => null, save_seen: () => null } });
  select("p1");
  render(<App />);
  await openPrThenTicket(9);
  await waitFor(() => expect(currentRows().map((b) => b.textContent)).toEqual([expect.stringMatching(/item 10/)]));
});
