import { expect, test, vi } from "vitest";
import { act, fireEvent, render, screen, waitFor } from "@testing-library/react";
import App from "../App";
import { OWNER_ME } from "../mock/shared";
import { project, serve, select, stored, chatsFor, called, THREE, listed, queued } from "./App.helpers";

test("the owner has the chats under the queue, a tab each", async () => {
  select("p1");
  serve({ projects: THREE, shared: chatsFor(OWNER_ME) });
  render(<App />);
  await waitFor(() => expect(document.querySelector("#queue > #chat")).not.toBeNull());
  expect(screen.getAllByRole("tab").map((t) => t.textContent)).toEqual(["Queue jump", "Billing launch", "Site copy", "Weekly review"]);
});

test("with sharing switched off the owner has no chat and no Collaborate button", async () => {
  select("p1");
  serve({ projects: [project("p1", "Alpha")], shared: chatsFor(OWNER_ME, undefined, false) });
  render(<App />);
  await waitFor(() => expect(called("list_chats")).toBe(true));
  await screen.findAllByText("Alpha");
  expect(document.getElementById("chat")).toBeNull();
  expect(screen.queryByRole("button", { name: /^Collaborate/ })).toBeNull();
});

test("while a chat is open the sidebar lists only its projects, and minimising the chat lists them all", async () => {
  select("p1");
  localStorage.setItem("chatTab", "2");
  serve({ projects: THREE, shared: chatsFor(OWNER_ME) });
  render(<App />);
  await screen.findByText("Projects in Billing launch. Minimise the chat to see them all.");
  expect([listed("Alpha"), listed("Beta"), listed("Gamma")]).toEqual([true, true, false]);
  fireEvent.click(screen.getByRole("button", { name: "Collaborate" }));
  expect(listed("Gamma")).toBe(true);
  expect(screen.queryByText(/^Projects in Billing launch/)).toBeNull();
});

test("an open chat also lists its projects hidden below the agent work line, until it is minimised", async () => {
  select("p1");
  localStorage.setItem("chatTab", "2");
  const projects = [project("p1", "Alpha"), project("p2", "Beta", { below_line: true }), project("p3", "Gamma", { below_line: true })];
  serve({ projects, shared: chatsFor(OWNER_ME) });
  render(<App />);
  await screen.findByText("Projects in Billing launch. Minimise the chat to see them all.");
  fireEvent.click(screen.getByRole("button", { name: "Collaborate" }));
  fireEvent.click(screen.getByText("agent work line"));
  await waitFor(() => expect([listed("Alpha"), listed("Beta"), listed("Gamma")]).toEqual([true, false, false]));
  fireEvent.click(screen.getByRole("button", { name: /^Collaborate/ }));
  await screen.findByText("Projects in Billing launch. Minimise the chat to see them all.");
  expect([listed("Alpha"), listed("Beta"), listed("Gamma")]).toEqual([true, true, false]);
  fireEvent.click(screen.getByRole("button", { name: "Collaborate" }));
  expect([listed("Alpha"), listed("Beta"), listed("Gamma")]).toEqual([true, false, false]);
});

test("a saved selection outside the open chat moves to the chat's first project, in the main pane and the queue", async () => {
  select("p3");
  localStorage.setItem("chatTab", "2");
  serve({ projects: THREE, queue: [queued(8, "p1"), queued(9, "p3")], listed: true, shared: chatsFor(OWNER_ME) });
  render(<App />);
  await screen.findByText("Projects in Billing launch. Minimise the chat to see them all.");
  await waitFor(() => expect(stored()).toEqual({ project: "p1", view: null, brief: null }));
  expect(screen.getAllByRole("button", { name: /^Queue of Alpha/ }).length).toBeGreaterThan(0);
  await screen.findByText("item 8");
  expect(screen.queryByText("item 9")).toBeNull();
});

test("minimised, any project can be picked; opening the chat again moves back to the project it showed", async () => {
  select("p2");
  localStorage.setItem("chatTab", "2");
  serve({ projects: THREE, shared: chatsFor(OWNER_ME) });
  render(<App />);
  await screen.findByText("Projects in Billing launch. Minimise the chat to see them all.");
  fireEvent.click(screen.getByRole("button", { name: "Collaborate" }));
  fireEvent.click(screen.getAllByText("Gamma").find((e) => e.matches("button.name"))!);
  await waitFor(() => expect(stored()).toEqual({ project: "p3", view: null, brief: null }));
  await act(async () => {});
  expect(stored()).toEqual({ project: "p3", view: null, brief: null });
  fireEvent.click(screen.getByRole("button", { name: /^Collaborate/ }));
  await screen.findByText("Projects in Billing launch. Minimise the chat to see them all.");
  await waitFor(() => expect(stored()).toEqual({ project: "p2", view: null, brief: null }));
});

test("opening a chat again with nothing saved for it moves a project outside it to the chat's first project", async () => {
  select("p3");
  serve({ projects: THREE, shared: chatsFor(OWNER_ME) });
  render(<App />);
  await waitFor(() => expect(document.querySelector("#queue > #chat")).not.toBeNull());
  await waitFor(() => expect(stored()).toEqual({ project: "p1", view: null, brief: null }));
  localStorage.removeItem("chatShown");
  fireEvent.click(screen.getByRole("button", { name: "Collaborate" }));
  fireEvent.click(screen.getAllByText("Gamma").find((e) => e.matches("button.name"))!);
  await waitFor(() => expect(stored()).toEqual({ project: "p3", view: null, brief: null }));
  fireEvent.click(screen.getByRole("button", { name: /^Collaborate/ }));
  await waitFor(() => expect(stored()).toEqual({ project: "p1", view: null, brief: null }));
});

test("an owner whose open chat has no projects keeps the project shown", async () => {
  select("p2");
  serve({ projects: THREE, shared: chatsFor(OWNER_ME, [[]]) });
  render(<App />);
  await waitFor(() => expect(document.querySelector("#queue > #chat")).not.toBeNull());
  await act(async () => {});
  expect(stored()).toEqual({ project: "p2", view: null, brief: null });
});

test("projects cannot be dragged into a new order while the sidebar lists only a chat's projects", async () => {
  select("p1");
  localStorage.setItem("chatTab", "2");
  serve({ projects: THREE, shared: chatsFor(OWNER_ME) });
  render(<App />);
  await screen.findByText("Projects in Billing launch. Minimise the chat to see them all.");
  const list = screen.getByRole("list", { name: "Projects" });
  list.setPointerCapture = vi.fn();
  const name = list.querySelector("li.row[data-id='p1'] .row-main .name")!;
  fireEvent.pointerDown(name, { button: 0, clientY: 0, pointerType: "mouse" });
  fireEvent.pointerMove(list, { buttons: 1, clientY: 50, pointerType: "mouse" });
  expect(list.querySelector(".dragging")).toBeNull();
  fireEvent.pointerUp(list);
  fireEvent.click(screen.getByRole("button", { name: "Collaborate" }));
  fireEvent.pointerDown(list.querySelector("li.row[data-id='p1'] .row-main .name")!, { button: 0, clientY: 0, pointerType: "mouse" });
  fireEvent.pointerMove(list, { buttons: 1, clientY: 50, pointerType: "mouse" });
  expect(list.querySelector("li.row[data-id='p1']")!.className).toContain("dragging");
  fireEvent.pointerCancel(list);
});

test("while an All chat is open the sidebar lists every project and they can be dragged into a new order", async () => {
  select("p1");
  localStorage.setItem("chatTab", "4");
  serve({ projects: THREE, shared: chatsFor(OWNER_ME) });
  render(<App />);
  await screen.findByRole("button", { name: "Chat context: All projects" });
  expect([listed("Alpha"), listed("Beta"), listed("Gamma")]).toEqual([true, true, true]);
  expect(document.querySelector(".chat-focus")).toBeNull();
  const list = screen.getByRole("list", { name: "Projects" });
  list.setPointerCapture = vi.fn();
  fireEvent.pointerDown(list.querySelector("li.row[data-id='p1'] .row-main .name")!, { button: 0, clientY: 0, pointerType: "mouse" });
  fireEvent.pointerMove(list, { buttons: 1, clientY: 50, pointerType: "mouse" });
  expect(list.querySelector("li.row[data-id='p1']")!.className).toContain("dragging");
  fireEvent.pointerCancel(list);
});
