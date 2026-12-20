// The helpers in sharing.ts and the chat context dialog, rendered with Tauri's back end mocked.
import { act, fireEvent, render, renderHook, screen, waitFor } from "@testing-library/react";
import { expect, test, vi } from "vitest";
import { ChatContextDialog } from "./dialogs";
import { OWNER, type Device, asking, isReadOnly, useDevices, useInvites, useWhoami } from "./sharing";
import { CHATS, DEVICES, GUEST_ME, PEOPLE } from "./mock/shared";
import { backend, button, calls, dialog, fail, handlers, stubDialogs } from "./sharing.helpers";

stubDialogs();
const QUEUE_JUMP = CHATS[0].info;
const device = (key: string, access: Device["access"]): Device => ({ key, name: key, access, added_at: "2026-12-01T10:00:00Z" });

// ---------------------------------------------------------------------------------------------------------------------
// sharing.ts

test("asking picks the first device waiting for an answer whose prompt was not closed", () => {
  const devices = [device("a", "read"), device("b", "asking"), device("c", "asking")];
  expect(asking(devices, [])?.key).toBe("b");
  expect(asking(devices, ["b"])?.key).toBe("c");
  expect(asking(devices, ["b", "c"])).toBeNull();
});

test("isReadOnly is true for anyone but full access", () => {
  expect(isReadOnly(OWNER)).toBe(false);
  expect(isReadOnly(GUEST_ME)).toBe(true);
  expect(isReadOnly({ ...OWNER, access: "none" })).toBe(true);
});

test("useWhoami starts as the owner and takes the back end's answer", async () => {
  backend({ whoami: () => GUEST_ME });
  const { result } = renderHook(() => useWhoami());
  expect(result.current).toBe(OWNER);
  await waitFor(() => expect(result.current).toEqual(GUEST_ME));
});

test("useWhoami stays the owner when the back end fails", async () => {
  backend({ whoami: fail("down") });
  const { result } = renderHook(() => useWhoami());
  await act(async () => {});
  expect(result.current).toBe(OWNER);
  expect(calls("whoami")).toHaveLength(1);
});

test("useDevices asks nothing while off, then every 5 seconds and on reload, keeping the last answer on a failure", async () => {
  vi.useFakeTimers();
  backend({ list_devices: () => DEVICES });
  const { result, rerender } = renderHook(({ on }) => useDevices(on), { initialProps: { on: false } });
  await act(async () => {});
  expect(calls("list_devices")).toHaveLength(0);
  rerender({ on: true });
  await act(async () => {});
  expect(result.current.devices).toEqual(DEVICES);
  handlers.list_devices = fail("down");
  await act(async () => void vi.advanceTimersByTime(5000));
  expect(calls("list_devices")).toHaveLength(2);
  expect(result.current.devices).toEqual(DEVICES);
  await act(async () => result.current.reload());
  expect(calls("list_devices")).toHaveLength(3);
});

test("useInvites asks about its chat every 5 seconds and on reload, and a first failure gives an empty list", async () => {
  vi.useFakeTimers();
  backend({ invites: fail("down") });
  const { result } = renderHook(() => useInvites(1));
  expect(result.current.invites).toBeNull();
  await act(async () => {});
  expect(result.current.invites).toEqual([]);
  handlers.invites = () => PEOPLE;
  await act(async () => void vi.advanceTimersByTime(5000));
  expect(result.current.invites).toEqual(PEOPLE);
  handlers.invites = fail("down");
  await act(async () => result.current.reload());
  expect(result.current.invites).toEqual(PEOPLE);
  expect(calls("invites")).toEqual([{ chat: 1 }, { chat: 1 }, { chat: 1 }]);
});

// ---------------------------------------------------------------------------------------------------------------------
// ChatContextDialog

const PROJECTS = [
  { id: "harness", name: "Harness" },
  { id: "api", name: "Billing API" },
];
const box = (name: string) => screen.getByRole("checkbox", { name }) as HTMLInputElement;

function contextDialog(chat: typeof QUEUE_JUMP | null, start: string[], projects = PROJECTS, startAll = false) {
  const onDone = vi.fn();
  const onClose = vi.fn();
  render(<ChatContextDialog chat={chat} projects={projects} start={start} startAll={startAll} onDone={onDone} onClose={onClose} />);
  return { onDone, onClose };
}

test("a new chat takes a title and the projects ticked, kept in the order they are listed", async () => {
  const started = { ...QUEUE_JUMP, id: 4, title: "Launch", projects: ["harness", "api"] };
  backend({ new_chat: () => started });
  const { onDone, onClose } = contextDialog(null, ["api"]);
  expect(dialog().open).toBe(true);
  expect(screen.getByRole("heading").textContent).toBe("New chat");
  expect(box("Billing API").checked).toBe(true);
  fireEvent.change(screen.getByRole("textbox", { name: "Title" }), { target: { value: "Launch" } });
  fireEvent.click(box("Harness"));
  fireEvent.click(box("Billing API"));
  fireEvent.click(box("Billing API"));
  fireEvent.click(button("Start chat"));
  await waitFor(() => expect(onClose).toHaveBeenCalled());
  expect(calls("new_chat")).toEqual([{ title: "Launch", all: false, projects: ["harness", "api"] }]);
  expect(onDone).toHaveBeenCalledWith(started);
});

test("a chat's projects are changed in place, with no title to give", async () => {
  backend({ set_chat_context: () => ({ ...QUEUE_JUMP, projects: [] }) });
  const { onDone } = contextDialog(QUEUE_JUMP, ["harness"]);
  expect(screen.getByRole("heading").textContent).toBe("Projects in Queue jump");
  expect(screen.queryByRole("textbox", { name: "Title" })).toBeNull();
  fireEvent.click(box("Harness"));
  fireEvent.click(button("Save"));
  await waitFor(() => expect(onDone).toHaveBeenCalled());
  expect(calls("set_chat_context")).toEqual([{ chat: 1, all: false, projects: [] }]);
});

const ALL = "All projects, including ones added later";

test("All, ticked on opening, ticks and locks every project's box, and starts the chat with All", async () => {
  backend({ new_chat: () => ({ ...QUEUE_JUMP, all: true, projects: [] }) });
  const { onDone } = contextDialog(null, ["api"], PROJECTS, true);
  expect(box(ALL).checked).toBe(true);
  for (const name of ["Harness", "Billing API"]) {
    expect(box(name).checked).toBe(true);
    expect(box(name).disabled).toBe(true);
  }
  fireEvent.click(button("Start chat"));
  await waitFor(() => expect(onDone).toHaveBeenCalled());
  expect(calls("new_chat")).toEqual([{ title: "", all: true, projects: ["api"] }]);
});

test("unticking All gives back the projects picked before, and saves them", async () => {
  backend({ set_chat_context: () => QUEUE_JUMP });
  const { onDone } = contextDialog({ ...QUEUE_JUMP, all: true, projects: [] }, ["harness"], PROJECTS, true);
  fireEvent.click(box(ALL));
  expect(box("Harness").checked).toBe(true);
  expect(box("Billing API").checked).toBe(false);
  expect(box("Billing API").disabled).toBe(false);
  fireEvent.click(button("Save"));
  await waitFor(() => expect(onDone).toHaveBeenCalled());
  expect(calls("set_chat_context")).toEqual([{ chat: 1, all: false, projects: ["harness"] }]);
});

test("a failed save shows why, keeps the dialog open and the buttons on", async () => {
  backend({ set_chat_context: fail("Unknown project gone.") });
  const { onDone, onClose } = contextDialog(QUEUE_JUMP, ["harness"]);
  fireEvent.click(button("Save"));
  await screen.findByText("Unknown project gone.");
  expect(dialog().open).toBe(true);
  expect(button("Save").disabled).toBe(false);
  expect(onDone).not.toHaveBeenCalled();
  expect(onClose).not.toHaveBeenCalled();
});

test("with no projects the dialog says so, and Cancel closes it", () => {
  const { onClose } = contextDialog(null, [], []);
  expect(screen.getByText("No projects yet.")).toBeTruthy();
  fireEvent.click(button("Cancel"));
  expect(onClose).toHaveBeenCalled();
  expect(calls("new_chat")).toEqual([]);
});
