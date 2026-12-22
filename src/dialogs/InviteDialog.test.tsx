// The Invite dialog: one-time invite links to a chat, and the people who opened one.
import { act, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { expect, test, vi } from "vitest";
import { InviteDialog } from "../dialogs";
import { CHATS, PEOPLE } from "../mock/shared";
import { backend, button, calls, dialog, fail, handlers, stubDialogs } from "../sharing.helpers";

stubDialogs();
const QUEUE_JUMP = CHATS[0].info;
const LINK = "https://harness-relay.x.workers.dev/m/room/#invite=1.code.key";

// Daniel and Priya are invited to Queue jump.
function inviteDialog(people = PEOPLE.slice(0, 2)) {
  backend({
    invites: () => people,
    create_invite_link: () => LINK,
    remove_invite: (a: { login: string }) => (people = people.filter((p) => p.login !== a.login)),
  });
  const onClose = vi.fn();
  render(<InviteDialog chat={QUEUE_JUMP} onClose={onClose} />);
  return onClose;
}

test("the Invite dialog names its chat and lists the people invited as badges", async () => {
  inviteDialog();
  expect(dialog().open).toBe(true);
  expect(screen.getByRole("heading", { level: 2 }).textContent).toBe("Invite people to Queue jump");
  expect(calls("invites")).toEqual([{ chat: 1 }]);
  await screen.findByRole("button", { name: "Remove Daniel" });
  expect(button("Remove Priya")).toBeTruthy();
  expect(screen.getByText("Daniel").closest("li")!.className).toBe("invite-badge");
  expect(screen.getByText("Daniel").closest("li")!.title).toMatch(/^invited /);
});

test("Create invite link shows a link to copy, and the next one replaces it", async () => {
  const writeText = vi.fn().mockResolvedValue(undefined);
  Object.assign(navigator, { clipboard: { writeText } });
  inviteDialog();
  expect(screen.queryByRole("button", { name: "Copy link" })).toBeNull();
  fireEvent.click(button("Create invite link"));
  await screen.findByText(LINK);
  expect(screen.getByText(/It works once, for the first browser that opens it, within 7 days/)).toBeTruthy();
  fireEvent.click(button("Copy link"));
  await waitFor(() => expect(writeText).toHaveBeenCalledWith(LINK));
  handlers.create_invite_link = () => `${LINK}2`;
  fireEvent.click(button("Create another invite link"));
  await screen.findByText(`${LINK}2`);
  expect(calls("create_invite_link")).toEqual([{ chat: 1 }, { chat: 1 }]);
});

test("Remove takes the invite back and reloads the list", async () => {
  inviteDialog();
  fireEvent.click(await screen.findByRole("button", { name: "Remove Daniel" }));
  await waitFor(() => expect(screen.queryByRole("button", { name: "Remove Daniel" })).toBeNull());
  expect(calls("remove_invite")).toEqual([{ chat: 1, login: "daniel@adeptmind.ai" }]);
});

test("the Invite dialog says when nobody is invited yet, and while the list loads", async () => {
  inviteDialog([]);
  expect(screen.getByText("Loading…")).toBeTruthy();
  await screen.findByText("Nobody yet.");
});

test("a failed invite link shows its error and leaves the button on", async () => {
  inviteDialog();
  handlers.create_invite_link = fail("A chat about no project has nothing to share.");
  fireEvent.click(button("Create invite link"));
  await screen.findByText("A chat about no project has nothing to share.");
  expect(button("Create invite link").disabled).toBe(false);
  expect(screen.queryByRole("button", { name: "Copy link" })).toBeNull();
});

test("on a chat about a list of projects, the Invite dialog says the people invited read only those", async () => {
  inviteDialog();
  expect(screen.getByText(/can read the projects in it, and nothing else in Harness/)).toBeTruthy();
  expect(screen.queryByRole("note")).toBeNull();
  await act(async () => {});
});

test("on an All chat, the Invite dialog warns that the people invited read every project, including ones added later", async () => {
  backend({ invites: () => [] });
  render(<InviteDialog chat={{ ...QUEUE_JUMP, all: true, projects: [] }} onClose={() => {}} />);
  expect(screen.getByRole("note").textContent).toMatch(/everyone you invite can read every project in Harness, including projects you\s+add later/);
  await act(async () => {});
});

test("Done closes the Invite dialog", async () => {
  const onClose = inviteDialog();
  fireEvent.click(button("Done"));
  expect(onClose).toHaveBeenCalled();
  await act(async () => {});
});
