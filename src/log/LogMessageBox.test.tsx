import { fireEvent, render, screen } from "@testing-library/react";
import { expect, test, vi } from "vitest";
import { LogView } from "../log";
import { phoneLayout } from "../util";
import { transcriptLog, backend, settle } from "./log.helpers";

const asking = { time: "2026-12-09T10:00:00Z", questions: [{ question: "Ready?", header: "Next", options: [], multiSelect: false }] };

function lockedLog(asked: unknown) {
  return (
    <LogView sessionId="s1" transcript="s1" agent={{ name: "Fix it", working: false, pane: "%7", asked: asked as never }} />
  );
}

test("while a question is open the message box and Send are disabled, with the reason on the row, and the draft is kept", async () => {
  backend({ transcript_log: transcriptLog(() => []) });
  const page = render(lockedLog(null));
  await settle();
  const box = screen.getByLabelText("Message to Fix it") as HTMLTextAreaElement;
  fireEvent.change(box, { target: { value: "my draft" } });
  page.rerender(lockedLog(asking));
  await settle();
  const row = document.querySelector(".log-send-row")!;
  expect(box.disabled).toBe(true);
  expect(screen.getByRole("button", { name: "Send" }).hasAttribute("disabled")).toBe(true);
  expect(row.getAttribute("title")).toBe("Answer or dismiss the question above before you continue.");
  expect(box.placeholder).toBe("Answer or dismiss the question above to continue");
  expect(document.getElementById(box.getAttribute("aria-describedby")!)?.textContent).toBe(row.getAttribute("title"));
  page.rerender(lockedLog(null));
  await settle();
  expect(box.disabled).toBe(false);
  expect(box.value).toBe("my draft");
  expect(row.hasAttribute("title")).toBe(false);
  expect(box.placeholder).toBe("");
  expect(box.getAttribute("aria-describedby")).toBeNull();
  expect(screen.getByRole("button", { name: "Send" }).hasAttribute("disabled")).toBe(false);
  expect(document.activeElement).toBe(box);
});

// The message box takes focus when an agent is shown, on the desktop.
const agentLog = (id: string, over: Record<string, unknown> = {}) => (
  <LogView sessionId={id} transcript={id} agent={{ name: `Agent ${id}`, working: false, pane: "%7", ...over }} />
);

const boxOf = (id: string) => screen.getByLabelText(`Message to Agent ${id}`);

test("showing an agent focuses its message box, and showing another agent focuses that one's", async () => {
  const page = render(agentLog("a"));
  await settle();
  expect(document.activeElement).toBe(boxOf("a"));
  (document.activeElement as HTMLElement).blur();
  page.rerender(agentLog("b"));
  await settle();
  expect(document.activeElement).toBe(boxOf("b"));
});

test("an agent that gets its terminal later gets the focus then", async () => {
  const page = render(agentLog("a", { pane: undefined }));
  await settle();
  page.rerender(agentLog("a"));
  await settle();
  expect(document.activeElement).toBe(boxOf("a"));
});

test("on a phone the message box does not take the focus, so the keyboard stays down", async () => {
  const phone = vi.spyOn(phoneLayout, "matches", "get").mockReturnValue(true);
  render(agentLog("a"));
  await settle();
  expect(document.activeElement).toBe(document.body);
  phone.mockRestore();
});

test("while a question is open the message box is left alone, and the Terminal tab keeps its focus", async () => {
  const page = render(agentLog("a", { asked: asking }));
  await settle();
  expect(document.activeElement).toBe(document.body);
  page.rerender(<LogView sessionId="a" transcript="a" terminal agent={{ name: "Agent a", working: false, pane: "%7" }} />);
  await settle();
  expect(document.activeElement).toBe(document.body);
});
