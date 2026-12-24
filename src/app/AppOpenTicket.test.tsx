import { expect, test } from "vitest";
import { act, render, screen, waitFor } from "@testing-library/react";
import App from "../App";
import { openAgent } from "../util";
import { item, project, select, serve } from "./App.helpers";

test("opening the conversation about a ticket's questions selects the ticket and brightens its Agent link", async () => {
  const ticket = item(7, "p1", { state: "clarify", agent_working: false });
  const conversation = item(8, "p1", { state: "talking", parent_id: 7, spawn_kind: "clarify", worker_session_id: "s8", worker_pane: "%8" });
  serve({ projects: [project("p1", "Alpha")], queue: [ticket, conversation], listed: true });
  select("p1");
  render(<App />);
  await screen.findAllByText("Alpha");
  const row = () => document.querySelector('.queue-item[data-id="7"]')!;
  await waitFor(() => expect(row()).not.toBeNull());
  expect(row().classList).not.toContain("open");
  act(() => openAgent(8, "p1"));
  await waitFor(() => expect(row().classList).toContain("open"));
  expect(row().querySelector("[aria-current]")?.textContent).toBe("Agent");
});
