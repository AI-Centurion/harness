import { act, cleanup, fireEvent, waitFor, within } from "@testing-library/react";
import { expect, test, vi } from "vitest";
import { hhmm, VOTE_EVENT, VotePopup, type OpenVote } from "../chat";
import { GUEST_ME } from "../mock/shared";
import { backend, calls, button, FULL, view, stub, chat, drawer, DANIEL_ASKS, RESULT, PRIYA_ASKS, OPEN, lineOf, voteDialog, asked, chatWith } from "./chat.helpers";

test("the popup asks whoever has not voted, naming who asks, the choices and when it ends", () => {
  const { unmount } = view(<VotePopup chat={chatWith(OPEN)} reload={() => {}} />, GUEST_ME);
  expect(voteDialog()).toBeNull();
  unmount();
  view(<VotePopup chat={chatWith(asked)} reload={() => {}} />, GUEST_ME);
  const dialog = voteDialog()!;
  expect(dialog.open).toBe(true);
  expect(within(dialog).getByRole("heading").textContent).toBe("Will asks you to vote");
  expect(dialog.querySelector(".vote-question")!.textContent).toBe(OPEN.question);
  expect([...dialog.querySelectorAll(".vote-buttons button")].map((b) => b.textContent)).toEqual(OPEN.choices);
  expect(dialog.textContent).toContain(`The vote ends at ${hhmm(OPEN.ends_at)}, or once everyone has voted.`);
});

test("a choice casts the vote, reloads the chat and closes the popup", async () => {
  backend({ cast_vote: () => null });
  const reload = vi.fn();
  view(<VotePopup chat={chatWith(asked)} reload={reload} />, GUEST_ME);
  fireEvent.click(button("Slide"));
  await waitFor(() => expect(reload).toHaveBeenCalled());
  expect(calls("cast_vote")).toEqual([{ chat: 1, voteId: OPEN.id, choice: "Slide" }]);
  expect(voteDialog()).toBeNull();
});

test("a vote that fails keeps the popup open with the reason", async () => {
  backend({
    cast_vote: () => {
      throw "That vote has ended.";
    },
  });
  view(<VotePopup chat={chatWith(asked)} reload={() => {}} />, GUEST_ME);
  fireEvent.click(button("Fade"));
  await waitFor(() => expect(within(voteDialog()!).getByRole("alert").textContent).toBe("That vote has ended."));
  expect(button("Fade").disabled).toBe(false);
});

test("Not now sets the vote aside, shows the next, and the line's Vote button brings it back", () => {
  const second: OpenVote = { ...asked, id: 3, message_id: 6, question: DANIEL_ASKS.text, name: "Priya" };
  chat(stub({ chat: chatWith(asked, second), reload: vi.fn() }), GUEST_ME);
  expect(within(voteDialog()!).getByRole("heading").textContent).toBe("Will asks you to vote");
  fireEvent.click(button("Not now"));
  expect(within(voteDialog()!).getByRole("heading").textContent).toBe("Priya asks you to vote");
  fireEvent.click(button("Not now"));
  expect(voteDialog()).toBeNull();
  fireEvent.click(within(lineOf(PRIYA_ASKS.text)).getByRole("button", { name: "Vote" }));
  expect(within(voteDialog()!).getByRole("heading").textContent).toBe("Will asks you to vote");
  act(() => {
    dispatchEvent(new CustomEvent(VOTE_EVENT, { detail: 99 }));
  });
  expect(within(voteDialog()!).getByRole("heading").textContent).toBe("Will asks you to vote");
});

test("the drawer asks for a vote whether it is open or not, and the open drawer asks only once", () => {
  drawer({ chat: chatWith(asked) });
  expect(document.getElementById("chat")).toBeNull();
  expect(voteDialog()!.open).toBe(true);
  cleanup();
  drawer({ chat: chatWith(asked), open: true });
  expect(document.querySelectorAll("dialog[aria-labelledby='vote-title']")).toHaveLength(1);
});

test("a result line counts each choice, names who chose it, and who did not vote when time ran out", () => {
  chat(stub({ chat: FULL, reload: vi.fn() }));
  const line = document.querySelector(".chat-vote")!;
  expect(line.querySelector(".chat-meta")!.textContent).toBe(`Will vote result · time ran out ${hhmm(RESULT.at)}`);
  expect(line.querySelector(".vote-question")!.textContent).toBe(RESULT.vote!.question);
  expect([...line.querySelectorAll(".vote-tallies li")].map((li) => li.textContent)).toEqual(["Yes2 votesWill, Priya", "No0 votes"]);
  expect([...line.querySelectorAll(".vote-bar-fill")].map((b) => (b as HTMLElement).style.width)).toEqual(["100%", "0%"]);
  expect(line.querySelector(".vote-missed")!.textContent).toBe("Did not vote: Daniel");
});

test("a result lists the choice with the most votes first, sized against the largest count, and keeps tied choices in order", () => {
  const tallies = [
    { choice: "No", voters: ["Daniel"] },
    { choice: "Maybe", voters: ["Ann"] },
    { choice: "Yes", voters: ["Will", "Priya"] },
  ];
  const sorted = { ...RESULT, id: 22, vote: { ...RESULT.vote!, tallies } };
  const none = { ...RESULT, id: 23, vote: { ...RESULT.vote!, tallies: [{ choice: "A", voters: [] }] } };
  chat(stub({ chat: { ...FULL, messages: [sorted, none], votes: [] }, reload: vi.fn() }));
  const [first, second] = document.querySelectorAll(".chat-vote");
  expect([...first.querySelectorAll(".vote-choice")].map((c) => c.textContent)).toEqual(["Yes", "No", "Maybe"]);
  expect([...first.querySelectorAll(".vote-bar-fill")].map((b) => (b as HTMLElement).style.width)).toEqual(["100%", "50%", "50%"]);
  expect(tallies.map((t) => t.choice)).toEqual(["No", "Maybe", "Yes"]);
  expect(second.querySelector(".vote-bar-fill")!.getAttribute("style")).toContain("width: 0%");
  expect(second.querySelector(".vote-voters")).toBeNull();
});

test("a result everyone voted in says so and names nobody missing; a result line with no result shows only its heading", () => {
  const everyone = { ...RESULT, id: 20, vote: { ...RESULT.vote!, timed_out: false, missed: [] } };
  const empty = { ...RESULT, id: 21, vote: null };
  chat(stub({ chat: { ...FULL, messages: [everyone, empty], votes: [] }, reload: vi.fn() }));
  const [done, bare] = document.querySelectorAll(".chat-vote");
  expect(done.querySelector(".chat-meta")!.textContent).toContain("vote result · everyone voted");
  expect(done.querySelector(".vote-missed")).toBeNull();
  expect(bare.querySelector(".vote-question")).toBeNull();
  expect(bare.querySelector(".chat-meta")!.textContent).toContain("vote result · everyone voted");
});
