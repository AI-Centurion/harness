import { beforeEach, describe, expect, test, vi } from "vitest";
import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import { invoke } from "@tauri-apps/api/core";
import App from "../App";
import { GUEST_ME, OWNER_ME } from "../mock/shared";
import { serve, select, stored, chatsFor, called, THREE, tab, queued } from "./App.helpers";

const openRow = () => document.querySelector(".queue-item.open")?.textContent ?? null;

describe("switching chats", () => {
  beforeEach(() => {
    // jsdom has no modal dialogs; the chat's context opens in one.
    HTMLDialogElement.prototype.showModal = function () {
      this.open = true;
    };
  });

  test("the queue and pane move to the new chat's project, and back to the project and item the old chat showed", async () => {
    select("p2");
    localStorage.setItem("chatTab", "2");
    serve({ projects: THREE, queue: [queued(8, "p2"), queued(9, "p3")], listed: true, shared: chatsFor(OWNER_ME) });
    render(<App />);
    fireEvent.click(await screen.findByText("item 8"));
    await waitFor(() => expect(openRow()).toContain("item 8"));
    await tab("Site copy");
    await waitFor(() => expect(stored()).toEqual({ project: "p3", view: null, brief: null }));
    await screen.findByText("item 9");
    expect(openRow()).toBeNull();
    await tab("Billing launch");
    await waitFor(() => expect(stored()).toEqual({ project: "p2", view: null, brief: 8 }));
    expect(openRow()).toContain("item 8");
  }, 15000);

  test("the project shown when the chats first read is the one the first chat shows again", async () => {
    select("p2");
    localStorage.setItem("chatTab", "2");
    serve({ projects: THREE, shared: chatsFor(OWNER_ME) });
    render(<App />);
    await tab("Site copy");
    await waitFor(() => expect(stored()).toEqual({ project: "p3", view: null, brief: null }));
    await tab("Billing launch");
    await waitFor(() => expect(stored()).toEqual({ project: "p2", view: null, brief: null }));
  });

  test("a project picked by hand while a chat is open stays when the chat reads again", async () => {
    select("p1");
    localStorage.setItem("chatTab", "2");
    serve({ projects: THREE, shared: chatsFor(OWNER_ME) });
    render(<App />);
    await screen.findByRole("button", { name: "Chat context: Alpha, Beta" });
    fireEvent.click(screen.getAllByText("Beta").find((e) => e.matches("button.name"))!);
    await waitFor(() => expect(stored()).toEqual({ project: "p2", view: null, brief: null }));
    const reads = vi.mocked(invoke).mock.calls.filter(([c]) => c === "list_chats").length;
    fireEvent.change(screen.getByRole("textbox", { name: "Message" }), { target: { value: "hi" } });
    fireEvent.click(screen.getByRole("button", { name: "Send" }));
    await waitFor(() => expect(vi.mocked(invoke).mock.calls.filter(([c]) => c === "list_chats").length).toBeGreaterThan(reads));
    expect(stored()).toEqual({ project: "p2", view: null, brief: null });
  });

  test("the item open in the same project and view closes on a switch and opens again on the way back", async () => {
    select("p1");
    localStorage.setItem("chatTab", "1");
    serve({ projects: THREE, queue: [queued(8, "p1")], listed: true, shared: chatsFor(OWNER_ME) });
    render(<App />);
    fireEvent.click(await screen.findByText("item 8"));
    await waitFor(() => expect(openRow()).toContain("item 8"));
    await tab("Billing launch");
    await waitFor(() => expect(openRow()).toBeNull());
    expect(stored()).toEqual({ project: "p1", view: null, brief: null });
    await tab("Queue jump");
    await waitFor(() => expect(openRow()).toContain("item 8"));
  });

  test("the owner keeps the project shown when the new chat has no projects", async () => {
    select("p2");
    localStorage.setItem("chatTab", "2");
    serve({ projects: THREE, shared: chatsFor(OWNER_ME, [["p1"], ["p1", "p2"], []]) });
    render(<App />);
    await screen.findByRole("button", { name: /^Chat context: / });
    await tab("Site copy");
    await waitFor(() => expect(screen.getByRole("tab", { name: "Site copy" }).getAttribute("aria-selected")).toBe("true"));
    expect(stored()).toEqual({ project: "p2", view: null, brief: null });
  });

  test("an All chat opens the first project, and a project the chat showed that has left it is not shown again", async () => {
    select("p2");
    localStorage.setItem("chatTab", "2");
    const s = chatsFor(OWNER_ME);
    serve({ projects: THREE, shared: s });
    render(<App />);
    await screen.findByRole("button", { name: /^Chat context: / });
    await tab("Weekly review");
    await waitFor(() => expect(stored()).toEqual({ project: "p1", view: null, brief: null }));
    // Billing launch drops Beta; a message sent makes the chats read again.
    s.chats[1].info.projects = ["p3"];
    const reads = vi.mocked(invoke).mock.calls.filter(([c]) => c === "list_chats").length;
    fireEvent.change(screen.getByRole("textbox", { name: "Message" }), { target: { value: "hi" } });
    fireEvent.click(screen.getByRole("button", { name: "Send" }));
    await waitFor(() => expect(vi.mocked(invoke).mock.calls.filter(([c]) => c === "list_chats").length).toBeGreaterThan(reads));
    await tab("Billing launch");
    await waitFor(() => expect(stored()).toEqual({ project: "p3", view: null, brief: null }));
  });

  test("with nothing shown in it yet, a chat opens the view its Claude last showed when that is in the chat", async () => {
    vi.stubGlobal("ResizeObserver", class { observe() {} disconnect() {} });
    select("p1");
    localStorage.setItem("chatTab", "1");
    const s = chatsFor(OWNER_ME, [["p1"], ["p1", "p2"], ["p3"]]);
    s.chats[1].info.view = { kind: "project", key: "p2" };
    s.chats[2].info.view = { kind: "project", key: "p1" };
    s.chats[3].info.view = { kind: "brief", key: "8" };
    serve({ projects: THREE, queue: [queued(8, "p3")], listed: true, shared: s });
    render(<App />);
    await waitFor(() => expect(called("list_all_queue")).toBe(true));
    await tab("Billing launch");
    await waitFor(() => expect(stored()).toEqual({ project: "p2", view: null, brief: null }));
    await tab("Site copy");
    await waitFor(() => expect(stored()).toEqual({ project: "p3", view: null, brief: null }));
    await tab("Weekly review");
    await waitFor(() => expect(stored()).toEqual({ project: "p3", view: null, brief: 8 }));
    await waitFor(() => expect(openRow()).toContain("item 8"));
  });

  test("a guest switching chats moves to the new chat's project and back", async () => {
    select("p1");
    localStorage.setItem("chatTab", "1");
    const s = chatsFor(GUEST_ME, [["p1"], ["p2"]]);
    serve({ projects: THREE, me: GUEST_ME, shared: s });
    render(<App />);
    await waitFor(() => expect(document.querySelector("#queue > #chat")).not.toBeNull());
    expect(stored()).toEqual({ project: "p1", view: null, brief: null });
    await tab("Billing launch");
    await waitFor(() => expect(stored()).toEqual({ project: "p2", view: null, brief: null }));
    await tab("Queue jump");
    await waitFor(() => expect(stored()).toEqual({ project: "p1", view: null, brief: null }));
  });

  test("a guest whose chat has no projects shows none from the start", async () => {
    select(null);
    serve({ projects: THREE, me: GUEST_ME, shared: chatsFor(GUEST_ME, [[]]) });
    render(<App />);
    await screen.findByText("Pick a project in the chat.");
    expect(stored()).toEqual({ project: null, view: null, brief: null });
  });

  test("a guest switching to a chat with no projects shows none", async () => {
    select("p1");
    localStorage.setItem("chatTab", "1");
    const s = chatsFor(GUEST_ME, [["p1"], []]);
    serve({ projects: THREE, me: GUEST_ME, shared: s });
    render(<App />);
    await waitFor(() => expect(document.querySelector("#queue > #chat")).not.toBeNull());
    await tab("Billing launch");
    await waitFor(() => expect(stored()).toEqual({ project: null, view: null, brief: null }));
  });
});
