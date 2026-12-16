import { act, fireEvent, screen, waitFor, within } from "@testing-library/react";
import { expect, test, vi } from "vitest";
import { hhmm, looksLikeQuestion, votes } from "../chat";
import { GUEST_ME } from "../mock/shared";
import { backend, calls, button, FULL, stub, chat, DANIEL_ASKS, PRIYA_ASKS, OPEN, lineOf, asked, chatWith } from "./chat.helpers";

const startIcon = () => screen.queryAllByRole("button", { name: "Put this question to a vote" });

const iconLines = () => startIcon().map((b) => b.closest("li")!.querySelector(".chat-text")!.textContent);

const ASKS_CLAUDE = "@Claude why keepOrderUntilGone and not a stable key on the rows?";

const startOn = (text: string) => fireEvent.click(within(lineOf(text)).getByRole("button", { name: "Put this question to a vote" }));

const startDialog = () => document.querySelector("dialog[aria-labelledby='vote-start-title']") as HTMLDialogElement | null;

test("a line looks like a question when its text, less code, ends with a question mark", () => {
  expect(looksLikeQuestion("Ship it today?")).toBe(true);
  expect(looksLikeQuestion("  Ship it today?  \n")).toBe(true);
  expect(looksLikeQuestion("Ship it today.")).toBe(false);
  expect(looksLikeQuestion("Is it `a?`")).toBe(false);
  expect(looksLikeQuestion("Which one?\n```\nx?\n```")).toBe(true);
  expect(looksLikeQuestion("Look:\n```\nwhy?\n```")).toBe(false);
  expect(looksLikeQuestion("")).toBe(false);
});

test("votes are counted as 1 vote, or N votes", () => {
  expect([0, 1, 2].map(votes)).toEqual(["0 votes", "1 vote", "2 votes"]);
});

test("only question lines with no open vote have the vote icon, with a tooltip saying what it does", () => {
  chat(stub({ chat: { ...FULL, votes: [] }, reload: vi.fn() }));
  expect(iconLines()).toEqual([ASKS_CLAUDE, DANIEL_ASKS.text, PRIYA_ASKS.text]);
  expect(startIcon()[0].title).toBe("Click to put this question to a vote");
});

test("a line with an open vote says until when instead of the icon; a Vote button only shows to who has not voted", () => {
  const { unmount } = chat(stub({ chat: FULL, reload: vi.fn() }));
  const open = lineOf(PRIYA_ASKS.text).querySelector(".chat-vote-open")!;
  expect(open.textContent).toBe(`Voting until ${hhmm(OPEN.ends_at)}`);
  expect(iconLines()).toEqual([ASKS_CLAUDE, DANIEL_ASKS.text]);
  unmount();
  chat(stub({ chat: chatWith(asked), reload: vi.fn() }), GUEST_ME);
  expect(within(lineOf(PRIYA_ASKS.text)).getByRole("button", { name: "Vote" })).toBeTruthy();
});

test("the vote icon opens a dialog with the question, two empty choices and five minutes; Cancel starts nothing", () => {
  chat(stub({ chat: { ...FULL, votes: [] }, reload: vi.fn() }));
  startOn(DANIEL_ASKS.text);
  const dialog = startDialog()!;
  expect(dialog.open).toBe(true);
  expect(dialog.querySelector(".vote-question")!.textContent).toBe(DANIEL_ASKS.text);
  expect(within(dialog).getAllByRole("textbox").map((i) => (i as HTMLInputElement).value)).toEqual(["", ""]);
  expect((within(dialog).getByRole("spinbutton") as HTMLInputElement).value).toBe("5");
  expect(button("Start vote").disabled).toBe(true);
  fireEvent.click(button("Cancel"));
  expect(startDialog()).toBeNull();
  expect(calls("start_vote")).toEqual([]);
});

test("choices can be added up to ten and removed down to two", () => {
  chat(stub({ chat: { ...FULL, votes: [] }, reload: vi.fn() }));
  fireEvent.click(startIcon()[0]);
  expect(button("Remove choice 1").disabled).toBe(true);
  for (let i = 2; i < 10; i++) fireEvent.click(button("Add a choice"));
  expect(screen.getAllByRole("textbox", { name: /^Choice/ })).toHaveLength(10);
  expect(button("Add a choice").disabled).toBe(true);
  fireEvent.change(screen.getByRole("textbox", { name: "Choice 2" }), { target: { value: "second" } });
  fireEvent.click(button("Remove choice 1"));
  expect(screen.getAllByRole("textbox", { name: /^Choice/ })).toHaveLength(9);
  expect((screen.getByRole("textbox", { name: "Choice 1" }) as HTMLInputElement).value).toBe("second");
  expect(button("Add a choice").disabled).toBe(false);
});

async function fillVote(reload = vi.fn()) {
  chat(stub({ chat: { ...FULL, votes: [] }, reload }));
  startOn(DANIEL_ASKS.text);
  fireEvent.change(screen.getByRole("textbox", { name: "Choice 1" }), { target: { value: "Yes" } });
  fireEvent.change(screen.getByRole("textbox", { name: "Choice 2" }), { target: { value: "No" } });
  fireEvent.change(screen.getByRole("spinbutton"), { target: { value: "0" } });
  expect(button("Start vote").disabled).toBe(true);
  fireEvent.change(screen.getByRole("spinbutton"), { target: { value: "10" } });
  return reload;
}

test("Start vote sends the line, the choices and the minutes, reloads the chat and closes", async () => {
  backend({ start_vote: () => null });
  const reload = await fillVote();
  fireEvent.click(button("Start vote"));
  await waitFor(() => expect(startDialog()).toBeNull());
  expect(calls("start_vote")).toEqual([{ chat: 1, messageId: DANIEL_ASKS.id, choices: ["Yes", "No"], minutes: 10 }]);
  expect(reload).toHaveBeenCalled();
});

test("a vote that cannot start keeps the dialog open with the reason", async () => {
  let fail!: (e: string) => void;
  backend({ start_vote: () => new Promise((_, reject) => (fail = reject)) });
  const reload = await fillVote();
  fireEvent.click(button("Start vote"));
  expect(button("Starting…").disabled).toBe(true);
  await act(async () => fail("Two choices are the same."));
  expect(within(startDialog()!).getByRole("alert").textContent).toBe("Two choices are the same.");
  expect(button("Start vote").disabled).toBe(false);
  expect(reload).not.toHaveBeenCalled();
});
