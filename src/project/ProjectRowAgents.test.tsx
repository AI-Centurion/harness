import { fireEvent, screen } from "@testing-library/react";
import { expect, test, vi } from "vitest";
import { row, trigger } from "./ProjectRow.helpers";

test("running workers show a robot head each and conversations a speech bubble each, just before the actions button", () => {
  row({ agents: { workers: 1, conversations: 2 } });
  const group = screen.getByRole("img", { name: "1 agent and 2 conversations running" });
  expect(group.textContent).toBe("");
  expect(group.querySelectorAll("svg.agent-icon")).toHaveLength(1);
  expect(group.querySelectorAll("svg.chat-icon")).toHaveLength(2);
  expect(group.getAttribute("title")).toBe("1 agent and 2 conversations running");
  expect(group.nextElementSibling).toBe(trigger());
});

test("running agents of one kind read without the other kind, in the singular or plural", () => {
  const r = row({ agents: { workers: 3, conversations: 0 } });
  expect(screen.getByRole("img", { name: "3 agents running" }).querySelectorAll("svg")).toHaveLength(3);
  r.rerender({ agents: { workers: 0, conversations: 1 } });
  expect(screen.getByRole("img", { name: "1 conversation running" }).querySelectorAll("svg.chat-icon")).toHaveLength(1);
});

test("no running agents or conversations show no icons", () => {
  const r = row();
  expect(document.querySelector(".agent-bubbles")).toBeNull();
  r.rerender({ agents: { workers: 0, conversations: 0 } });
  expect(document.querySelector(".agent-bubbles")).toBeNull();
});

test("an agent on GitHub shows GitHub's mark in place of its robot head", () => {
  row({ agents: { workers: 2, githubWorkers: 1, conversations: 0 } });
  const heads = screen.getByRole("img", { name: "2 agents running" }).querySelectorAll("svg.agent-icon");
  expect([...heads].map((head) => head.querySelector("rect") === null)).toEqual([true, false]);
});

test("a click on the agents' icons or the row's empty space selects the project, and a click on its actions button does not", () => {
  const onSelect = vi.fn();
  row({ agents: { workers: 1, conversations: 1 }, selected: false, onSelect });
  fireEvent.click(document.querySelector(".agent-bubbles svg.chat-icon")!);
  expect(onSelect).toHaveBeenCalledTimes(1);
  fireEvent.click(document.querySelector(".row-main")!);
  expect(onSelect).toHaveBeenCalledTimes(2);
  fireEvent.click(trigger());
  expect(onSelect).toHaveBeenCalledTimes(2);
});
