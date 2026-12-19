import { render, screen } from "@testing-library/react";
import { expect, test } from "vitest";
import { backend } from "../chat/chat.helpers";
import { SLACK_THREADS, slackAnswers } from "../mock/slack";
import { SlackReply } from "./SlackReply";
import { type SlackThread } from "./types";

const [BILLING_THREAD, ANN_DM] = SLACK_THREADS;
const placeholder = () => (screen.getByRole("textbox", { name: "Reply" }) as HTMLInputElement).placeholder;

test.each<[string, SlackThread, string]>([
  ["a thread", BILLING_THREAD, "Reply in the thread"],
  ["a channel", { ...BILLING_THREAD, reply_to: "channel" }, "Reply in billing"],
  ["a DM", ANN_DM, "Reply to ann"],
])("replies to %s say where they go", (_, thread, reply) => {
  backend(slackAnswers(true));
  render(<SlackReply thread={thread} />);
  expect(placeholder()).toBe(reply);
});
