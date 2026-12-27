import { fireEvent, render, screen } from "@testing-library/react";
import { expect, test } from "vitest";
import { LogView } from "../log";
import { transcriptLog, backend, calls, fail, later, settle, edit } from "./log.helpers";

// The Trail switch, and whether the log's tool calls are one line of boxes.
const trailSwitch = () => screen.getByRole("switch", { name: "Trail" }) as HTMLInputElement;

const boxed = () => document.querySelector(".log-steps") !== null;

function trailLog(project: string | null, sessionId = "s1") {
  const page = (id: string) => <LogView sessionId={id} transcript={id} agent={{ name: "Fix it", working: false, pane: "%7" }} project={project} />;
  const { rerender, unmount } = render(page(sessionId));
  return { rerender: (id: string) => rerender(page(id)), unmount };
}

test("without a project, Trail is on until turned off, and turning it off is kept in localStorage", async () => {
  backend({ transcript_log: transcriptLog(() => [edit("1")]) });
  trailLog(null);
  await settle();
  expect(trailSwitch().checked).toBe(true);
  expect(boxed()).toBe(true);
  fireEvent.click(trailSwitch());
  expect(trailSwitch().checked).toBe(false);
  expect(boxed()).toBe(false);
  expect(localStorage.getItem("trail:log:s1")).toBe("false");
  fireEvent.click(trailSwitch());
  expect(trailSwitch().checked).toBe(true);
  expect(localStorage.getItem("trail:log:s1")).toBeNull();
  expect(calls("save_project_state")).toEqual([]);
});

test("without a project, Trail starts off when localStorage says so", () => {
  localStorage.setItem("trail:log:s1", "false");
  trailLog(null);
  expect(trailSwitch().checked).toBe(false);
});

test("without a project, a new log reads its own key", async () => {
  localStorage.setItem("trail:log:s2", "false");
  const { rerender } = trailLog(null);
  expect(trailSwitch().checked).toBe(true);
  rerender("s2");
  await settle();
  expect(trailSwitch().checked).toBe(false);
  rerender("s1");
  await settle();
  expect(trailSwitch().checked).toBe(true);
});

test("with a project, Trail is read from the project's state", async () => {
  backend({ get_project_state: () => ({ "trail:log:s1": false }) });
  trailLog("p1");
  expect(trailSwitch().checked).toBe(true);
  await settle();
  expect(calls("get_project_state")).toContainEqual({ id: "p1" });
  expect(trailSwitch().checked).toBe(false);
});

test("with a project, Trail stays on when the project's state has no setting", async () => {
  localStorage.setItem("trail:log:s1", "false");
  backend({ get_project_state: () => ({}) });
  trailLog("p1");
  await settle();
  expect(trailSwitch().checked).toBe(true);
});

test("with a project, turning Trail off saves false and turning it on clears the setting", async () => {
  backend({ get_project_state: () => ({}) });
  trailLog("p1");
  await settle();
  fireEvent.click(trailSwitch());
  expect(trailSwitch().checked).toBe(false);
  fireEvent.click(trailSwitch());
  expect(trailSwitch().checked).toBe(true);
  expect(calls("save_project_state")).toEqual([
    { id: "p1", state: { "trail:log:s1": false } },
    { id: "p1", state: { "trail:log:s1": null } },
  ]);
  expect(localStorage.getItem("trail:log:s1")).toBeNull();
});

test("with a project, a failed read or save leaves Trail as it was", async () => {
  backend({ get_project_state: fail("no state"), save_project_state: fail("disk full") });
  trailLog("p1");
  await settle();
  expect(trailSwitch().checked).toBe(true);
  fireEvent.click(trailSwitch());
  await settle();
  expect(trailSwitch().checked).toBe(false);
});

test("with a project, a setting that arrives after the log has gone is dropped", async () => {
  const state = later<Record<string, unknown>>();
  backend({ get_project_state: () => state.promise });
  const { unmount } = trailLog("p1");
  unmount();
  state.resolve({ "trail:log:s1": false });
  await settle();
  expect(calls("get_project_state")).toContainEqual({ id: "p1" });
});

test("Trail shows a Bash call's command as one line past its cd, and with Trail off the whole command", async () => {
  const bash = (key: string, arg: string) => ({ key, time: null, kind: "tool", name: "Bash", arg, result: "ok" });
  const first = "cd /w/x\ngit add -A\ngit commit -m x";
  backend({ transcript_log: transcriptLog(() => [bash("a", first), bash("b", "cd /w/x\n\nnpm test")]) });
  render(<LogView sessionId="s1" transcript="s1" agent={{ name: "Fix it", working: true, pane: "%7" }} project={null} />);
  await settle();
  expect([...document.querySelectorAll(".step")].map((s) => s.getAttribute("title"))).toEqual(["Bash git add -A"]);
  expect([...document.querySelectorAll(".log-tool-argument")].map((a) => a.textContent)).toEqual(["npm test"]);
  fireEvent.click(trailSwitch());
  expect([...document.querySelectorAll(".log-tool-argument")].map((a) => a.textContent)).toEqual([first, "cd /w/x\n\nnpm test"]);
});
