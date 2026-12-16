import { expect, test } from "vitest";
import { render } from "@testing-library/react";
import App from "../App";
import { project, session, item, serve, select, countOf, settle } from "./App.helpers";

test("a blocked session makes the count pulse", async () => {
  serve({
    projects: [project("p1", "Alpha", { session_ids: ["b1"] })],
    sessions: [session("b1", { asking: true, blocked: "a permission prompt" })],
  });
  select("p1");
  render(<App />);
  await settle("Alpha", () =>
    expect(countOf("Alpha")).toEqual({
      label: "1 thing waiting for you: 1 question; an agent has stopped until you act",
      text: "1",
      blocked: true,
    }),
  );
});

test("a blocked worker of the project makes its count pulse; one of another project does not", async () => {
  serve({
    projects: [project("p1", "Alpha"), project("p2", "Beta")],
    queue: [item(7, "p1", { agent_asking: true, agent_blocked: "a usage limit" }), item(8, "p2", { agent_asking: true })],
  });
  select("p1");
  render(<App />);
  await settle("Alpha", () => expect(countOf("Alpha")?.blocked).toBe(true));
  expect(countOf("Beta")).toEqual({ label: "1 thing waiting for you: 1 question", text: "1", blocked: false });
});

test("a blocked worker of another project does not make this project's count pulse", async () => {
  serve({
    projects: [project("p1", "Alpha"), project("p2", "Beta")],
    queue: [item(7, "p1", { agent_asking: true }), item(8, "p2", { agent_blocked: "a usage limit" })],
  });
  select("p1");
  render(<App />);
  await settle("Alpha", () => expect(countOf("Alpha")?.text).toBe("1"));
  expect(countOf("Alpha")?.blocked).toBe(false);
});

test("a blocked session that the worker row already counts still makes the count pulse only through the worker", async () => {
  serve({
    projects: [project("p1", "Alpha", { session_ids: ["b1"] })],
    sessions: [session("b1", { asking: true, blocked: "a prompt", sessionId: "shared" })],
    queue: [item(7, "p1", { agent_asking: true, worker_session_id: "shared" })],
  });
  select("p1");
  render(<App />);
  await settle("Alpha", () => expect(countOf("Alpha")?.text).toBe("1"));
  expect(countOf("Alpha")?.blocked).toBe(false);
});
