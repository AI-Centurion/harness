// The System project's Runs: each helper run with its role's icon, working until it ends, and a pick opens its transcript.
import { fireEvent, render, screen } from "@testing-library/react";
import { expect, test, vi } from "vitest";
import * as transport from "../transport";

vi.mock("../transport", async (original) => ({ ...(await original<typeof transport>()), invoke: vi.fn(async () => null) }));
import { SYSTEM_RUNS } from "../mock/system";
import { SystemRunsGroup } from "./SystemRunsGroup";

test("lists each run with its role's icon, and a pick shows that run's transcript", async () => {
  vi.mocked(transport.invoke).mockImplementation(async (cmd) => (cmd === "list_system_runs" ? SYSTEM_RUNS : null));
  const onView = vi.fn();
  render(<SystemRunsGroup project="system" open rowKey="system-row" view={null} onView={onView} />);
  fireEvent.click(await screen.findByText("#42 in harness"));
  expect(onView).toHaveBeenCalledWith({ session: "system-row", run: "sid-run-5", label: "#42 in harness" });
  for (const name of ["Triager", "Judge", "Slack triager", "Context mapper"]) expect(screen.getAllByLabelText(name).length).toBeGreaterThan(0);
  expect(screen.getByText("#39 in harness").closest("li")!.title).toBe("Harness quit during the run.");
});
