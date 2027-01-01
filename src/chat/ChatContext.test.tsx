import { fireEvent, screen, waitFor, within } from "@testing-library/react";
import { expect, test, vi } from "vitest";
import { type SharedChatState } from "../chat";
import { COMMENT_THREADS } from "../mock/comments";
import { GUEST_ME, OWNER_ME } from "../mock/shared";
import { type Whoami } from "../sharing";
import { QUEUE_LINK_EVENT } from "../util";
import { calls, button, INVITES, BILLING, SITE, WEEKLY, FULL, SHOWN, stub, empty, chat, asPhone, peopleDialog, projectsDialog, contextDialog } from "./chat.helpers";

test("a guest's chat has no New chat, no project editor, no Add people, no Remove and no end button", () => {
  chat(stub(), GUEST_ME);
  for (const name of ["New chat", "End Queue jump"]) expect(screen.queryByRole("button", { name })).toBeNull();
  expect(screen.queryByRole("button", { name: /^Send to Claude/ })).toBeNull();
  expect(screen.getByText("Will can send this to Claude")).toBeTruthy();
  fireEvent.click(button("People in Queue jump: 4"));
  const people = peopleDialog()!;
  expect([...people.querySelectorAll(".chat-chip")].map((c) => c.textContent)).toEqual(["Daniel", "Priya", "Will", "Claude"]);
  expect([...people.querySelectorAll(".chat-chip")].map((c) => c.getAttribute("title"))).toEqual([null, null, "host", "the chat's Claude"]);
  expect(within(people).queryByRole("button", { name: /^Remove/ })).toBeNull();
  expect(within(people).queryByRole("button", { name: "Add people" })).toBeNull();
  fireEvent.click(within(people).getByRole("button", { name: "Done" }));
  expect(peopleDialog()).toBeNull();
  fireEvent.click(button("Chat context: Harness"));
  expect(contextDialog()).toBeNull();
  expect(within(projectsDialog()!).getByRole("heading").textContent).toBe("Projects in Queue jump");
});

test("a chat with no projects cannot be shared yet, and says so", () => {
  chat(empty({ ...SITE, projects: [] }));
  expect(button("Chat context: no projects").textContent).toBe("0");
  expect(screen.getByText("Add a project to the chat to invite people to it. They read only the projects in it.")).toBeTruthy();
  fireEvent.click(button("People in Site copy: 2"));
  expect(within(peopleDialog()!).queryByRole("button", { name: "Add people" })).toBeNull();
});

test("an All chat's context button says All, people can be added, and it asks for no project", () => {
  chat(empty(WEEKLY));
  expect(button("Chat context: All projects").textContent).toBe("All");
  expect(screen.getByText("Nobody is invited yet. Send someone an invite link with the person button on this chat's tab; they read this chat's projects and chat here.")).toBeTruthy();
  fireEvent.click(button("People in Weekly review: 2"));
  expect(within(peopleDialog()!).getByRole("button", { name: "Add people" })).toBeTruthy();
});

test("with no chats, the owner is told to start one and a guest that they are in none; neither can send", () => {
  const none = { list: { chats: [], sharing: true }, current: null, chat: null, focus: null };
  const owner = chat(stub(none));
  expect(screen.getByText("No chats yet. Start one with New chat, about the projects you pick.")).toBeTruthy();
  expect(document.querySelector(".chat-context")).toBeNull();
  expect(document.querySelector(".chat-send")).toBeNull();
  expect(document.querySelector(".chat-bar")).toBeNull();
  expect(button("New chat")).toBeTruthy();
  owner.unmount();
  chat(stub(none), GUEST_ME);
  expect(screen.getByText("You are not in any chat.")).toBeTruthy();
});

test("the owner's chat with projects, nobody invited and no messages says how to invite", () => {
  chat(empty());
  expect(screen.getByText("Nobody is invited yet. Send someone an invite link with the person button on this chat's tab; they read this chat's projects and chat here.")).toBeTruthy();
});

test("one invite or one message leaves out how to invite, and a picked comment tab shows no empty-chat hint", () => {
  const started = (over: Partial<NonNullable<SharedChatState["chat"]>>) => {
    const shared = empty();
    return stub({ ...shared, chat: { ...shared.chat!, ...over } });
  };
  const invited = chat(started({ invites: INVITES.slice(0, 1) }));
  expect(screen.queryByText(/Nobody is invited yet/)).toBeNull();
  invited.unmount();
  const talked = chat(started({ messages: FULL.messages.slice(0, 1) }));
  expect(screen.queryByText(/Nobody is invited yet/)).toBeNull();
  talked.unmount();
  chat(stub({ ...empty(), comments: { ...empty().comments, current: COMMENT_THREADS[0] } }));
  expect(document.querySelector(".chat-empty")).toBeNull();
});

test("on the phone, the empty chat says to invite from the Mac, and people cannot be added", () =>
  asPhone(() => {
    chat(empty());
    expect(screen.getByText("Nobody is invited yet. Invite people from Harness on the Mac.")).toBeTruthy();
    fireEvent.click(button("People in Site copy: 2"));
    expect(within(peopleDialog()!).queryByRole("button", { name: "Add people" })).toBeNull();
  }));

test("the empty-chat hint is gone once someone is invited, once there are messages, for a guest, and before the chat is read", () => {
  const hint = () => document.querySelector(".chat-empty");
  const cases: [SharedChatState, Whoami][] = [
    [stub({ current: SITE, chat: { chat: SITE, messages: [], invites: INVITES, votes: [] } }), OWNER_ME],
    [stub({ current: SITE, chat: { chat: SITE, messages: FULL.messages, invites: [], votes: [] } }), OWNER_ME],
    [empty(), GUEST_ME],
  ];
  for (const [shared, me] of cases) {
    chat(shared, me).unmount();
    expect(hint()).toBeNull();
  }
  chat(stub({ current: SITE, chat: null }));
  expect(hint()).toBeTruthy();
});

test("a guest's context button lists the chat's projects, each opening; from the drawer it also leaves the chat for the pane", () => {
  const onProject = vi.fn();
  const shared = stub({ current: BILLING, chat: { chat: BILLING, messages: [], invites: [], votes: [] } });
  const first = chat(shared, GUEST_ME, { onProject });
  fireEvent.click(button("Chat context: Harness, Billing API"));
  expect([...projectsDialog()!.querySelectorAll(".chat-project")].map((b) => b.textContent)).toEqual(["Harness", "Billing API"]);
  fireEvent.click(within(projectsDialog()!).getByRole("button", { name: "Billing API" }));
  expect(onProject).toHaveBeenCalledWith("api");
  expect(projectsDialog()).toBeNull();
  expect(shared.leave).not.toHaveBeenCalled();
  first.unmount();
  chat(shared, GUEST_ME, { onProject, drawer: true });
  fireEvent.click(button("Chat context: Harness, Billing API"));
  fireEvent.click(within(projectsDialog()!).getByRole("button", { name: "Harness" }));
  expect(shared.leave).toHaveBeenCalledWith("pane");
});

test("a guest's All chat lists every project, and one with none says so", () => {
  const all = chat(empty(WEEKLY), GUEST_ME);
  fireEvent.click(button("Chat context: All projects"));
  expect([...projectsDialog()!.querySelectorAll(".chat-project")].map((b) => b.textContent)).toEqual(["Harness", "Billing API", "Site"]);
  all.unmount();
  chat(empty({ ...SITE, projects: [] }), GUEST_ME);
  fireEvent.click(button("Chat context: no projects"));
  expect(within(projectsDialog()!).getByText("This chat has no projects yet.")).toBeTruthy();
  fireEvent.click(within(projectsDialog()!).getByRole("button", { name: "Done" }));
  expect(projectsDialog()).toBeNull();
});

test("following an item out of the chat leaves for the queue; other clicks do not", () => {
  const shared = stub();
  chat(shared);
  const opened = vi.fn();
  addEventListener(QUEUE_LINK_EVENT, opened, { once: true });
  fireEvent.click(screen.getByRole("link", { name: "T103" }));
  expect(shared.leave).toHaveBeenCalledWith("queue");
  // The link's own handler runs first: leaving closes the drawer, and the browser then follows a link still unhandled.
  expect(opened).toHaveBeenCalledBefore(vi.mocked(shared.leave));
  fireEvent.click(screen.getByText("Good, I'll ask for that test."));
  expect(shared.leave).toHaveBeenCalledTimes(1);
});

test("Send to Claude types Claude's answer into the shown conversation's pane; with no pane there is no button", async () => {
  const shared = stub();
  const first = chat(shared);
  fireEvent.click(button("Send to Claude in Queue jump with Daniel"));
  await waitFor(() => expect(shared.reload).toHaveBeenCalled());
  expect(calls("send_chat_to_claude")).toEqual([{ id: 2, pane: "%3" }]);
  first.unmount();
  const second = chat(stub(), OWNER_ME, { shown: { ...SHOWN, pane: null } });
  expect(screen.queryByRole("button", { name: /^Send to Claude/ })).toBeNull();
  second.unmount();
  chat(stub(), OWNER_ME, { shown: null });
  expect(screen.queryByRole("button", { name: /^Send to Claude/ })).toBeNull();
});
