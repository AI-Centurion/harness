import { act, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, expect, test, vi } from "vitest";
import { type Worker } from "../util";
import { pr, worker } from "./SessionPanel.helpers";
import { PrAgents } from "./PrAgents";
import { type FileTrees } from "./types";

const home = { current: null };
const draw = (agents: Worker[], homeward: (id: number) => Worker | undefined) => (
  <ul>
    <PrAgents p={{ ...pr(1), cwd: "/r" }} depth={0} agents={agents} homeward={homeward} home={home} unread={new Set()} holdsTree={() => false} trees={{} as FileTrees} />
  </ul>
);
const flying = () => document.querySelector(".flying-home");
// jsdom has no AnimationEvent, so React listens for the prefixed name.
const endAnimation = (el: Element) => fireEvent(el, new Event("webkitAnimationEnd", { bubbles: true }));

afterEach(() => vi.useRealTimers());

test("an agent that stops working leaves a copy flying home that takes no clicks, gone when its animation ends", () => {
  const w = worker(1, { agent_working: true });
  const r = render(draw([w], () => undefined));
  const waiting = { ...w, agent_working: false };
  r.rerender(draw([], () => waiting));
  expect(flying()!.textContent).toContain("Worker 1");
  expect(flying()!.getAttribute("aria-hidden")).toBe("true");
  expect(flying()!.hasAttribute("inert")).toBe(true);
  // An animation ending on a row inside the copy does not land it; the copy's own does.
  endAnimation(flying()!.querySelector(".agent-row")!);
  expect(flying()).not.toBeNull();
  endAnimation(flying()!);
  expect(flying()).toBeNull();
  expect(screen.queryByText("Worker 1")).toBeNull();
});

test("a flying copy goes after the flight's time even with no animation end", () => {
  vi.useFakeTimers();
  const w = worker(1, { agent_working: true });
  const r = render(draw([w], () => undefined));
  r.rerender(draw([], () => ({ ...w, agent_working: false })));
  expect(flying()).not.toBeNull();
  act(() => vi.advanceTimersByTime(600));
  expect(flying()).toBeNull();
});

test("an agent whose pane closed or that left for an opened Agents group leaves no copy", () => {
  const r = render(draw([worker(1, { agent_working: true })], () => undefined));
  r.rerender(draw([], () => undefined));
  expect(flying()).toBeNull();
  expect(document.querySelector(".pr-agents")).toBeNull();
});

test("an agent that works again while flying shows once, in its place", () => {
  const w = worker(1, { agent_working: true });
  const r = render(draw([w], () => undefined));
  r.rerender(draw([], () => ({ ...w, agent_working: false })));
  r.rerender(draw([w], () => undefined));
  expect(flying()).toBeNull();
  expect(screen.getAllByText("Worker 1")).toHaveLength(1);
});
