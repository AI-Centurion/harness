import { describe, expect, test, vi } from "vitest";
import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import { invoke } from "@tauri-apps/api/core";
import App from "../App";
import { OWNER_ME } from "../mock/shared";
import { type Project } from "../util";
import { project, Backend, serve, select, chatsFor, called, THREE } from "./App.helpers";

describe("the agent work line", () => {
  // Each entry of the project list 20px tall, one under the other, so a pointer's height picks where a drag lands.
  const stack = () =>
    vi.spyOn(HTMLElement.prototype, "getBoundingClientRect").mockImplementation(function (this: HTMLElement) {
      const i = [...(this.parentElement?.children ?? [])].indexOf(this);
      return { top: i * 20, height: 20 } as DOMRect;
    });
  const entries = () => [...screen.getByRole("list", { name: "Projects" }).children].map((li) => li.getAttribute("data-id"));
  // Presses `from` and lets go at height `y` in the project list.
  function drag(from: Element, y: number) {
    const list = screen.getByRole("list", { name: "Projects" });
    list.setPointerCapture = vi.fn();
    fireEvent.pointerDown(from, { button: 0, clientY: 0, pointerType: "mouse" });
    fireEvent.pointerMove(list, { buttons: 1, clientY: y, pointerType: "mouse" });
    fireEvent.pointerUp(list);
  }
  // A back end that keeps the order and the line it is given, as reorder_projects does.
  function reordering(projects: Project[]) {
    const b: Backend = { projects };
    b.more = {
      reorder_projects: ({ ids, below }) => {
        b.projects = [
          ...(ids as string[]).map((id) => ({ ...projects.find((p) => p.id === id)!, below_line: (below as string[]).includes(id) })),
        ];
        return null;
      },
    };
    return b;
  }

  test("sits under the last project until a project is put below it", async () => {
    serve({ projects: THREE });
    render(<App />);
    await screen.findAllByText("Gamma");
    expect(entries()).toEqual(["p1", "p2", "p3", "__agent_line__"]);
    expect(screen.getByText("agent work line").closest("li")!.className).toBe("agent-line");
  });

  test("draws the projects below the line after it", async () => {
    serve({ projects: [project("p1", "Alpha", { below_line: true }), project("p2", "Beta")] });
    render(<App />);
    await screen.findAllByText("Alpha");
    expect(entries()).toEqual(["p2", "__agent_line__", "p1"]);
  });

  test("dragging the line above a project puts that project below it, and saves the order with it", async () => {
    stack();
    serve(reordering(THREE));
    render(<App />);
    await screen.findAllByText("Gamma");
    const line = document.querySelector("li.agent-line")!;
    drag(line.querySelector(".agent-line-label")!, 45);
    expect(vi.mocked(invoke)).toHaveBeenCalledWith("reorder_projects", { ids: ["p1", "p2", "p3"], below: ["p3"] });
    expect(entries()).toEqual(["p1", "p2", "__agent_line__", "p3"]);
    await waitFor(() => expect(entries()).toEqual(["p1", "p2", "__agent_line__", "p3"]));
  });

  test("dragging a project across the line moves it below the line, and back above it", async () => {
    stack();
    serve(reordering([project("p1", "Alpha"), project("p2", "Beta"), project("p3", "Gamma", { below_line: true })]));
    render(<App />);
    await screen.findAllByText("Gamma");
    const list = screen.getByRole("list", { name: "Projects" });
    drag(list.querySelector("li.row[data-id='p1'] .row-main .name")!, 1000);
    expect(vi.mocked(invoke)).toHaveBeenCalledWith("reorder_projects", { ids: ["p2", "p3", "p1"], below: ["p3", "p1"] });
    await waitFor(() => expect(entries()).toEqual(["p2", "__agent_line__", "p3", "p1"]));
    drag(list.querySelector("li.row[data-id='p1'] .row-main .name")!, 5);
    expect(vi.mocked(invoke)).toHaveBeenCalledWith("reorder_projects", { ids: ["p1", "p2", "p3"], below: ["p3"] });
    await waitFor(() => expect(entries()).toEqual(["p1", "p2", "__agent_line__", "p3"]));
  });

  test("marks where a dragged line will land, and dropping it where it was saves nothing", async () => {
    stack();
    serve(reordering(THREE));
    render(<App />);
    await screen.findAllByText("Gamma");
    const list = screen.getByRole("list", { name: "Projects" });
    list.setPointerCapture = vi.fn();
    fireEvent.pointerDown(list.querySelector(".agent-line-label")!, { button: 0, clientY: 70, pointerType: "mouse" });
    fireEvent.pointerMove(list, { buttons: 1, clientY: 5, pointerType: "mouse" });
    expect(list.querySelector("li.agent-line")!.className).toBe("agent-line dragging");
    expect(list.querySelector("li.row[data-id='p1']")!.className).toContain("drop-before");
    fireEvent.pointerMove(list, { buttons: 1, clientY: 75, pointerType: "mouse" });
    expect(list.querySelector(".drop-before, .drop-after")).toBeNull();
    fireEvent.pointerUp(list);
    expect(called("reorder_projects")).toBe(false);
  });

  test("the line is hidden while the sidebar lists only a chat's projects", async () => {
    select("p1");
    localStorage.setItem("chatTab", "2");
    serve({ projects: THREE, shared: chatsFor(OWNER_ME) });
    render(<App />);
    await screen.findByText("Projects in Billing launch. Minimise the chat to see them all.");
    expect(screen.queryByText("agent work line")).toBeNull();
  });
});
