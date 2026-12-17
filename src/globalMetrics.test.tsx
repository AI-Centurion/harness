import { fireEvent, render, screen, within } from "@testing-library/react";
import { expect, test, vi } from "vitest";
import { GlobalMetricsPane } from "./globalMetrics";
import { backend, calls } from "./chat/chat.helpers";
import { makeProject } from "./mock/fixtures";
import { globalMetrics } from "./mock/globalMetrics";
import { scenarioFrom } from "./mock/scenarios";

const projects = [makeProject("p1", "Widgets"), makeProject("p2", "Gadgets")];
const busy = scenarioFrom("");

test("the pane charts every project's days, and the dropdown asks again for one project", async () => {
  backend({ global_metrics: (a) => globalMetrics(busy, a.project) });
  const onClose = vi.fn();
  render(<GlobalMetricsPane projects={projects} onClose={onClose} />);
  for (const title of ["Pull requests merged per day", "Lines of code changed per day", "Tickets finished per day", "Average prompt size per day"])
    expect(within((await screen.findByRole("heading", { name: title })).parentElement!).getAllByLabelText(/^2026-11-30: /)).toHaveLength(1);
  expect(calls("global_metrics")).toEqual([{ project: null }]);
  const prompts = screen.getByRole("heading", { name: "Average prompt size per day" }).parentElement!;
  expect(within(prompts).getByText("before trimming")).toBeTruthy();
  expect(within(prompts).getByText("after trimming")).toBeTruthy();
  expect(prompts.querySelectorAll("polyline").length).toBeGreaterThanOrEqual(2);
  expect(within(prompts).getByLabelText(/^2026-11-30: [\d,]+ bytes before trimming, [\d,]+ bytes after trimming$/)).toBeTruthy();
  fireEvent.change(screen.getByRole("combobox", { name: "Project" }), { target: { value: "p2" } });
  expect(calls("global_metrics")).toEqual([{ project: null }, { project: "p2" }]);
  fireEvent.click(screen.getByRole("button", { name: "Close" }));
  expect(onClose).toHaveBeenCalled();
});

test("a pane with no days says none were recorded, and names the folders GitHub could not answer for", async () => {
  backend({ global_metrics: () => ({ days: [], unread: ["/r: gh failed"] }) });
  render(<GlobalMetricsPane projects={projects} onClose={() => {}} />);
  expect(await screen.findByText("GitHub could not be asked about /r: gh failed.")).toBeTruthy();
  expect(screen.getAllByText("None recorded.")).toHaveLength(4);
});

test("the mock answers nothing with no projects, and the same prompt sizes for any project", () => {
  expect(globalMetrics(scenarioFrom("?scenario=empty"), null)).toEqual({ days: [], unread: [] });
  const all = globalMetrics(busy, null).days;
  const one = globalMetrics(busy, busy.projects[0].id).days;
  expect(all).toHaveLength(21);
  expect(one.map((d) => d.avg_prompt_bytes)).toEqual(all.map((d) => d.avg_prompt_bytes));
  expect(one.reduce((a, d) => a + d.prs, 0)).toBeLessThan(all.reduce((a, d) => a + d.prs, 0));
});
