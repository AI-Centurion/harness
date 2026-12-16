import { act, fireEvent, screen } from "@testing-library/react";
import { expect, test } from "vitest";
import { prCache, type PullRequest, type Session } from "../util";
import { backend, calls, folder, pr, panel, heading, settle } from "./SessionPanel.helpers";

test("a session row's panel shows its idle note and its artifacts, with no + for files", async () => {
  backend({ session_artifacts: () => [{ title: "Plan", url: "https://claude.ai/a/1" }] });
  const session = { sessionId: "sid", cold: { minutes: 120, tokens: 150000 } } as Session;
  const r = panel({ session });
  expect(screen.getByText("Idle 2 h; the next message re-sends about 150,000 tokens.")).toBeTruthy();
  const plan = (await screen.findByText("Plan")).closest("button")!;
  expect(calls("session_artifacts")).toEqual([{ cwd: "sid", number: undefined, path: undefined, id: undefined }]);
  expect(plan.parentElement!.title).toBe("https://claude.ai/a/1");
  expect(plan.getAttribute("aria-current")).toBeNull();
  fireEvent.click(plan);
  expect(r.onView).toHaveBeenCalledWith({ session: "s", artifact: "https://claude.ai/a/1", label: "Plan" });
  fireEvent.click(screen.getByRole("button", { name: "Open in browser" }));
  expect(calls("open_url")).toEqual([{ url: "https://claude.ai/a/1" }]);
  r.rerender({ session: "s", artifact: "https://claude.ai/a/1" });
  expect(screen.getByText("Plan").closest("button")!.getAttribute("aria-current")).toBe("true");
  expect(screen.queryByRole("button", { name: "Add an important file" })).toBeNull();
  expect(screen.queryByText("Project context")).toBeNull();
  expect(screen.queryByRole("button", { name: "Add project context" })).toBeNull();
  fireEvent.click(heading("Artifacts"));
  expect((await screen.findByRole("button", { name: /^Artifacts/, expanded: false })).getAttribute("aria-label")).toBe("Artifacts, 1 hidden");
});

test("a session with no id asks for no artifacts", async () => {
  backend({ session_artifacts: () => [{ title: "Plan", url: "u" }] });
  panel({ session: { sessionId: null } as Session });
  await settle();
  expect(calls("session_artifacts")).toEqual([]);
  expect(screen.queryByText(/Idle/)).toBeNull();
});

test("a closed panel is inert", async () => {
  const r = panel({ selected: false });
  const slide = r.container.querySelector(".slide .slide") ?? r.container.querySelectorAll(".slide")[1];
  expect(slide!.getAttribute("data-open")).toBe("false");
  expect(slide!.hasAttribute("inert")).toBe(true);
});

test("a project with no folders fetches no pull requests and waits on Loading…", async () => {
  panel({ cwds: [] });
  await settle();
  expect(calls("pull_requests")).toEqual([]);
  expect(screen.getByText("Loading…")).toBeTruthy();
});

test("an answer that comes after the panel closed still updates the cache", async () => {
  const cwd = folder("r");
  let answer: (prs: PullRequest[]) => void = () => {};
  backend({ pull_requests: () => new Promise((r) => (answer = r)) });
  const r = panel({ cwds: [cwd] });
  await settle();
  r.unmount();
  await act(async () => answer([pr(1)]));
  expect(prCache.get(cwd)!.map((p) => p.number)).toEqual([1]);
  expect(r.onPrs).toHaveBeenCalledWith(cwd, [expect.objectContaining({ number: 1 })]);
});

test("Show all keeps the marks' column when a row has a mark", async () => {
  backend({ pull_requests: () => [pr(1, { checks: { state: "passed", failing: [] } }), pr(2, { involved: false })] });
  panel({ worktreePrsOnly: true });
  await screen.findByText("#1 b1");
  expect(screen.getByText("Show all").closest("button")!.querySelector("span.mark")).toBeTruthy();
});
