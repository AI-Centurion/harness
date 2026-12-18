import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import { expect, test } from "vitest";
import { backend, button, calls } from "../chat/chat.helpers";
import { SLACK_THREADS, slackAnswers } from "../mock/slack";
import { SignInAgain } from "./SignInAgain";
import { SlackReply } from "./SlackReply";

const [BILLING_THREAD, ANN_DM] = SLACK_THREADS;

test("Send posts the reply to the tab's conversation and empties the box; nothing posts before", async () => {
  backend(slackAnswers(true));
  render(<SlackReply thread={BILLING_THREAD} />);
  expect(button("Send").disabled).toBe(true);
  fireEvent.change(screen.getByRole("textbox", { name: "Reply" }), { target: { value: "looking now" } });
  expect(calls("slack_post_reply")).toEqual([]);
  fireEvent.click(button("Send"));
  await waitFor(() => expect(calls("slack_post_reply")).toEqual([{ id: 1, text: "looking now", images: [] }]));
  await waitFor(() => expect((screen.getByRole("textbox", { name: "Reply" }) as HTMLInputElement).value).toBe(""));
});

test("a reply that Slack refuses stays in the box with why", async () => {
  backend({ slack_post_reply: () => Promise.reject("Slack refused chat.postMessage: not_in_channel") });
  render(<SlackReply thread={ANN_DM} />);
  const box = screen.getByRole("textbox", { name: "Reply" }) as HTMLInputElement;
  expect(box.placeholder).toBe("Reply in DM with ann");
  fireEvent.change(box, { target: { value: "yes" } });
  fireEvent.click(button("Send"));
  expect((await screen.findByRole("alert")).textContent).toBe("Slack refused chat.postMessage: not_in_channel");
  expect(box.value).toBe("yes");
});

test("a sign-in without the image permission asks for one more, which the button runs; a full one asks nothing", async () => {
  backend(slackAnswers(true));
  const { unmount } = render(<SignInAgain />);
  fireEvent.click(await screen.findByRole("button", { name: "Sign in to Slack again" }));
  await waitFor(() => expect(screen.queryByRole("status")).toBeNull());
  expect(calls("slack_sign_in")).toHaveLength(1);
  unmount();
  render(<SignInAgain />);
  await waitFor(() => expect(calls("slack_status")).toHaveLength(2));
  expect(screen.queryByRole("status")).toBeNull();
});
