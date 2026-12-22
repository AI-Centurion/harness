import { beforeEach, expect, test, vi } from "vitest";
import { act, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import App from "../App";
import { GUEST_ME } from "../mock/shared";
import { followView } from "../chat";
import { phoneLayout } from "../util";
import { project, item, serve, select, stored, chatsFor, called, THREE } from "./App.helpers";

beforeEach(() => {
  // jsdom has no modal dialogs; the chat's context opens in one, and close fires `close` as a browser does.
  HTMLDialogElement.prototype.showModal = function () {
    this.open = true;
  };
  HTMLDialogElement.prototype.close = function () {
    this.open = false;
    this.dispatchEvent(new Event("close"));
  };
});

test("a guest in an All chat reads any project the server gives, and keeps the one shown", async () => {
  select("p3");
  localStorage.setItem("chatTab", "4");
  const s = chatsFor(GUEST_ME);
  s.chats[3].invited = [GUEST_ME.login];
  serve({ projects: THREE, me: GUEST_ME, shared: s });
  render(<App />);
  await screen.findByRole("button", { name: "Chat context: All projects" });
  expect(stored()).toEqual({ project: "p3", view: null, brief: null });
});

test("a project a guest picks from the chat's context opens in the main pane", async () => {
  select("p1");
  localStorage.setItem("chatTab", "2");
  serve({ projects: THREE, me: GUEST_ME, shared: chatsFor(GUEST_ME) });
  render(<App />);
  fireEvent.click(await screen.findByRole("button", { name: "Chat context: Alpha, Beta" }));
  fireEvent.click(within(document.querySelector("dialog[aria-labelledby='chat-projects-title']")!).getByRole("button", { name: "Beta" }));
  await waitFor(() => expect(stored()).toEqual({ project: "p2", view: null, brief: null }));
});

test("a view the chat's Claude shows opens: a project, its metrics, a pull request in the project with its folder or in the one shown, and an item", async () => {
  vi.stubGlobal("ResizeObserver", class { observe() {} disconnect() {} });
  select("p1");
  serve({ projects: THREE, queue: [item(8, "p3")], listed: true });
  render(<App />);
  await waitFor(() => expect(called("list_all_queue")).toBe(true));
  act(() => followView({ kind: "project", key: "p2" }));
  await waitFor(() => expect(stored()).toEqual({ project: "p2", view: null, brief: null }));
  act(() => followView({ kind: "project", key: "gone" }));
  act(() => followView({ kind: "metrics", key: "p1" }));
  await waitFor(() => expect(stored()).toEqual({ project: "p1", view: { session: "project", metrics: true }, brief: null }));
  act(() => followView({ kind: "pr", key: "/p2/sub#7" }));
  await waitFor(() => expect(stored()).toEqual({ project: "p2", view: { session: "project", pr: 7, cwd: "/p2/sub" }, brief: null }));
  act(() => followView({ kind: "pr", key: "/elsewhere#8" }));
  await waitFor(() => expect(stored()).toEqual({ project: "p2", view: { session: "project", pr: 8, cwd: "/elsewhere" }, brief: null }));
  act(() => followView({ kind: "brief", key: "8" }));
  await waitFor(() => expect(stored()).toEqual({ project: "p3", view: null, brief: 8 }));
});

test("a pull request the chat's Claude shows opens nothing when no project has its folder and none is shown", async () => {
  serve({ projects: THREE });
  render(<App />);
  await screen.findAllByText("Alpha");
  act(() => followView({ kind: "pr", key: "/elsewhere#8" }));
  expect(stored()).toEqual({ project: null, view: null, brief: null });
});

test("a guest has no sidebar and reads only the open chat's projects; when the project leaves the chat its pane closes", async () => {
  select("p3");
  const s = chatsFor(GUEST_ME);
  serve({ projects: THREE, me: GUEST_ME, shared: s });
  const { container } = render(<App />);
  await waitFor(() => expect(stored()).toEqual({ project: "p1", view: null, brief: null }));
  expect(container.querySelector(".app")!.classList.contains("guest")).toBe(true);
  expect(container.querySelector(".sidebar")).toBeNull();
  await waitFor(() => expect(document.querySelector("#queue > #chat")).not.toBeNull());
  s.chats[0].info.projects = [];
  fireEvent.change(screen.getByRole("textbox", { name: "Message" }), { target: { value: "hi" } });
  fireEvent.click(screen.getByRole("button", { name: "Send" }));
  await waitFor(() => expect(stored()).toEqual({ project: null, view: null, brief: null }));
  expect(screen.getByText("Pick a project in the chat.")).toBeTruthy();
  fireEvent.click(screen.getByRole("button", { name: "Open the chat" }));
  expect(document.getElementById("chat")!.className).toBe("chat drawer");
});

test("on the phone a guest opens the chat from the top bar, as a drawer, and a link out of it leaves Back to chat", async () => {
  const desktop = phoneLayout.matches;
  Object.defineProperty(phoneLayout, "matches", { value: true, configurable: true });
  try {
    select("p1");
    serve({ projects: [project("p1", "Alpha")], me: GUEST_ME, shared: chatsFor(GUEST_ME) });
    render(<App />);
    fireEvent.click(await screen.findByRole("button", { name: "Collaborate, 2 unread conversations" }));
    const chat = document.getElementById("chat")!;
    expect(chat.className).toBe("chat drawer");
    expect(document.querySelector("#queue #chat")).toBeNull();
    // The unread count comes with the list of chats; the open chat's messages are read only after that, so they can still
    // be on their way when the drawer opens.
    const link = await screen.findByRole("link", { name: "T103" });
    link.addEventListener("click", (e) => e.preventDefault());
    fireEvent.click(link);
    expect(document.getElementById("chat")).toBeNull();
    // Back to chat closes the queue drawer with history.back(), whose popstate jsdom fires later: wait for it here, or it
    // lands in the next test and moves that test's selection to the page this one left in the history.
    const closed = new Promise((r) => window.addEventListener("popstate", r, { once: true }));
    fireEvent.click(screen.getByRole("button", { name: "‹ Back to chat" }));
    expect(document.getElementById("chat")).not.toBeNull();
    // Queue jump is open and read; Billing launch's three lines are still unread.
    expect(screen.getByRole("button", { name: "Collaborate, 1 unread conversation" })).toBeTruthy();
    await closed;
  } finally {
    Object.defineProperty(phoneLayout, "matches", { value: desktop, configurable: true });
  }
});
