import { act, fireEvent, screen, waitFor, within } from "@testing-library/react";
import { expect, test } from "vitest";
import { OWNER_ME } from "../mock/shared";
import { backend, calls, button, BILLING, SITE, WEEKLY, PROJECTS, stub, empty, chat, peopleDialog, contextDialog, box } from "./chat.helpers";

test("a message is posted to the open chat and the box emptied; one that fails stays, with the error, until the next works", async () => {
  let fails = true;
  backend({
    post_chat: () => {
      if (fails) throw "The chat is closed.";
    },
  });
  const shared = stub();
  chat(shared);
  const input = screen.getByRole("textbox", { name: "Message" }) as HTMLInputElement;
  expect(button("Send").disabled).toBe(true);
  fireEvent.change(input, { target: { value: "hi" } });
  fireEvent.click(button("Send"));
  await screen.findByRole("alert");
  expect(screen.getByRole("alert").textContent).toBe("The chat is closed.");
  expect(input.value).toBe("hi");
  expect(shared.reload).not.toHaveBeenCalled();
  fails = false;
  fireEvent.click(button("Send"));
  await waitFor(() => expect(input.value).toBe(""));
  expect(calls("post_chat")).toEqual([
    { chat: 1, text: "hi" },
    { chat: 1, text: "hi" },
  ]);
  expect(screen.queryByRole("alert")).toBeNull();
  expect(shared.reload).toHaveBeenCalledTimes(1);
});

test("the people button lists the people and Claude; the owner removes a person invited, and the list stays open", async () => {
  backend({ remove_invite: () => {} });
  const shared = stub();
  chat(shared);
  fireEvent.click(button("People in Queue jump: 4"));
  const people = peopleDialog()!;
  expect(people.open).toBe(true);
  expect(document.activeElement).toBe(within(people).getByRole("button", { name: "Done" }));
  expect(within(people).getByRole("heading").textContent).toBe("People in Queue jump");
  expect([...people.querySelectorAll(".chat-chip")].map((c) => `${c.firstChild!.textContent} ${c.className}`)).toEqual(["Daniel chat-chip tone-guest-0", "Priya chat-chip tone-guest-1", "Will chat-chip tone-owner", "Claude chat-chip tone-claude"]);
  expect([...people.querySelectorAll(".chat-chip")].map((c) => c.querySelector("button")?.getAttribute("aria-label") ?? null)).toEqual(["Remove Daniel", "Remove Priya", null, null]);
  expect(within(people).queryByRole("button", { name: "Remove Will" })).toBeNull();
  const remove = within(people).getByRole("button", { name: "Remove Priya" });
  expect(remove.closest(".chat-chip")!.firstChild!.textContent).toBe("Priya");
  fireEvent.click(remove);
  await waitFor(() => expect(shared.reload).toHaveBeenCalled());
  expect(calls("remove_invite")).toEqual([{ chat: 1, login: "priya@adeptmind.ai" }]);
  expect(peopleDialog()).toBe(people);
});

test("Add people opens the Invite dialog for the open chat, and closing it reloads the chats and goes back to the list", async () => {
  backend({ tailnet_people: () => [] });
  const shared = stub();
  chat(shared);
  fireEvent.click(button("People in Queue jump: 4"));
  fireEvent.click(within(peopleDialog()!).getByRole("button", { name: "Add people" }));
  expect(peopleDialog()).toBeNull();
  const dialog = document.querySelector("dialog.invite") as HTMLDialogElement;
  await waitFor(() => expect(calls("tailnet_people")).toEqual([{ chat: 1 }]));
  act(() => dialog.close());
  expect(shared.reload).toHaveBeenCalled();
  expect(document.querySelector("dialog.invite")).toBeNull();
  expect(peopleDialog()!.open).toBe(true);
});

const ALL = "All projects, including ones added later";

test("New chat starts with All ticked and the shown project under it; starting it opens its tab, and the header does not fold", async () => {
  const started = { ...SITE, id: 5, title: "Launch", projects: ["harness", "site"] };
  backend({ new_chat: () => started });
  const shared = stub();
  chat(shared, OWNER_ME, { selected: "harness" });
  fireEvent.click(button("New chat"));
  expect(shared.fold.toggle).not.toHaveBeenCalled();
  const dialog = contextDialog()!;
  expect(within(dialog).getByRole("heading").textContent).toBe("New chat");
  expect(box(ALL).checked).toBe(true);
  fireEvent.click(box(ALL));
  expect(box("Harness").checked).toBe(true);
  fireEvent.change(within(dialog).getByRole("textbox", { name: "Title" }), { target: { value: "Launch" } });
  fireEvent.click(box("Site"));
  fireEvent.click(within(dialog).getByRole("button", { name: "Start chat" }));
  await waitFor(() => expect(contextDialog()).toBeNull());
  expect(calls("new_chat")).toEqual([{ title: "Launch", all: false, projects: ["harness", "site"] }]);
  expect(shared.pick).toHaveBeenCalledWith(5);
  expect(shared.reload).toHaveBeenCalled();
});

test("with no project shown, a new chat starts with All and no project under it", () => {
  chat(stub());
  fireEvent.click(button("New chat"));
  expect(box(ALL).checked).toBe(true);
  fireEvent.click(box(ALL));
  expect(PROJECTS.map((p) => box(p.name).checked)).toEqual([false, false, false]);
});

test("the owner's context button opens the project chooser, and editing an All chat opens with All ticked", () => {
  chat(empty(WEEKLY));
  fireEvent.click(button("Chat context: All projects"));
  expect(box(ALL).checked).toBe(true);
});

test("Edit projects opens the open chat's projects, and Cancel changes nothing", () => {
  chat(stub({ current: BILLING, chat: { chat: BILLING, messages: [], invites: [], votes: [] } }));
  fireEvent.click(button("Chat context: Harness, Billing API"));
  expect(within(contextDialog()!).getByRole("heading").textContent).toBe("Projects in Billing launch");
  expect(box(ALL).checked).toBe(false);
  expect(PROJECTS.map((p) => box(p.name).checked)).toEqual([true, true, false]);
  fireEvent.click(within(contextDialog()!).getByRole("button", { name: "Cancel" }));
  expect(contextDialog()).toBeNull();
  expect(calls("set_chat_context")).toEqual([]);
});

test("Edit projects saves the projects ticked in the open chat, then reloads", async () => {
  backend({ set_chat_context: () => ({ ...BILLING, projects: ["harness", "site"] }) });
  const shared = stub({ current: BILLING, chat: { chat: BILLING, messages: [], invites: [], votes: [] } });
  chat(shared);
  fireEvent.click(button("Chat context: Harness, Billing API"));
  fireEvent.click(box("Billing API"));
  fireEvent.click(box("Site"));
  fireEvent.click(within(contextDialog()!).getByRole("button", { name: "Save" }));
  await waitFor(() => expect(contextDialog()).toBeNull());
  expect(calls("set_chat_context")).toEqual([{ chat: BILLING.id, all: false, projects: ["harness", "site"] }]);
  expect(shared.pick).toHaveBeenCalledWith(BILLING.id);
  expect(shared.reload).toHaveBeenCalled();
});
