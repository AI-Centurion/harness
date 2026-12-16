import { expect, test, vi } from "vitest";
import { act, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { invoke } from "@tauri-apps/api/core";
import App from "../App";
import { project, Backend, serve, select, called } from "./App.helpers";

test("a paused project has a pause mark before its name, which shows once its queue is paused", async () => {
  select("p1");
  const b: Backend = { projects: [project("p1", "Alpha"), project("p2", "Beta", { paused: true })] };
  b.more = {
    set_queue_paused: ({ on }) => {
      b.projects = [{ ...b.projects[0], paused: on as boolean }, b.projects[1]];
      return null;
    },
  };
  serve(b);
  render(<App />);
  const beta = (await screen.findAllByText("Beta")).find((e) => e.matches("button.name"))!;
  expect(beta.firstElementChild!.getAttribute("aria-label")).toBe("Queue paused: no new item starts");
  const alpha = screen.getAllByText("Alpha").find((e) => e.matches("button.name"))!;
  expect(alpha.querySelector(".paused-icon")).toBeNull();
  fireEvent.click(await screen.findByRole("button", { name: "Pause the queue" }));
  await waitFor(() => expect(alpha.firstElementChild!.matches(".paused-icon")).toBe(true));
});

test("a pause that fails does not load the projects again", async () => {
  select("p1");
  serve({ projects: [project("p1", "Alpha")], more: { set_queue_paused: () => Promise.reject("no") } });
  render(<App />);
  fireEvent.click(await screen.findByRole("button", { name: "Pause the queue" }));
  const loads = () => vi.mocked(invoke).mock.calls.filter(([c]) => c === "list_projects").length;
  const before = loads();
  await waitFor(() => expect(called("set_queue_paused")).toBe(true));
  await act(async () => {});
  expect(loads()).toBe(before);
});
