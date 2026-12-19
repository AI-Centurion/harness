// The System project's Runs: each run in progress with its role's icon, a pick opens its transcript, and the group
// is gone while nothing runs.
import { fireEvent, render, screen } from "@testing-library/react";
import { expect, test, vi } from "vitest";
import * as transport from "../transport";

vi.mock("../transport", async (original) => ({ ...(await original<typeof transport>()), invoke: vi.fn(async () => null) }));
import { SYSTEM_RUNS } from "../mock/system";
import { SystemRunsGroup } from "./SystemRunsGroup";

const answer = (runs: typeof SYSTEM_RUNS) => vi.mocked(transport.invoke).mockImplementation(async (cmd) => (cmd === "list_system_runs" ? runs : null));

test("lists only the runs in progress, each with its role's icon, and a pick shows that run's transcript", async () => {
  answer(SYSTEM_RUNS);
  const onView = vi.fn();
  render(<SystemRunsGroup project="system" open rowKey="system-row" view={null} onView={onView} />);
  fireEvent.click(await screen.findByText("#42 in harness"));
  expect(onView).toHaveBeenCalledWith({ session: "system-row", run: "sid-run-5", label: "#42 in harness" });
  expect(screen.getByText("T121 in Harness")).toBeTruthy();
  for (const name of ["Triager", "Judge"]) expect(screen.getAllByLabelText(name).length).toBeGreaterThan(0);
  for (const ended of ["Slack: billing", "Map billing-api", "#39 in harness"]) expect(screen.queryByText(ended)).toBeNull();
});

test("draws no group and no Runs heading while no run is in progress", async () => {
  answer(SYSTEM_RUNS.map((r) => ({ ...r, ended_at: r.ended_at ?? "2026-12-01T12:00:00Z" })));
  const { container } = render(<SystemRunsGroup project="system" open rowKey="system-row" view={null} onView={vi.fn()} />);
  await vi.waitFor(() => expect(transport.invoke).toHaveBeenCalledWith("list_system_runs", expect.anything()));
  await new Promise((r) => setTimeout(r, 0));
  expect(container.innerHTML).toBe("");
  expect(screen.queryByText("Runs")).toBeNull();
});
