import { expect, test } from "vitest";
import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import App from "../App";
import { project, serve, select, stored } from "./App.helpers";

const timer = { id: 4, project: "p1", cron: "0 * * * *", prompt: "Check logs", paused: false, created: "2026-12-01T09:00:00Z", last_fired: null, next_fire: null, unread: 0 };

test("a timer picked in the sidebar opens its pane, and deleting it goes back to the project's page", async () => {
  let timers = [timer];
  serve({
    projects: [project("p1", "Alpha")],
    more: { list_timers: () => timers, timer_runs: () => [], delete_timer: () => void (timers = []) },
  });
  select("p1");
  render(<App />);
  fireEvent.click(await screen.findByRole("button", { name: "Check logs" }));
  expect(await screen.findByRole("heading", { name: "Check logs" })).toBeTruthy();
  expect(screen.getByText("Every hour")).toBeTruthy();
  await waitFor(() => expect(stored().view).toMatchObject({ timer: 4 }));
  fireEvent.click(screen.getByRole("button", { name: "Delete" }));
  fireEvent.click(screen.getByRole("button", { name: "Delete timer" }));
  await waitFor(() => expect(stored().view.timer).toBeUndefined());
});
