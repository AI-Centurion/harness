import { render, screen } from "@testing-library/react";
import { expect, test } from "vitest";
import { backend } from "../chat/chat.helpers";
import { SLACK_THREADS, slackAnswers } from "../mock/slack";
import { SlackReply } from "./SlackReply";
import { SlackView } from "./SlackView";
import { type SlackThread } from "./types";

const [BILLING_THREAD, ANN_DM] = SLACK_THREADS;
const placeholder = () => (screen.getByRole("textbox", { name: "Reply" }) as HTMLInputElement).placeholder;
const about = () => document.querySelector(".slack-about")?.textContent;

test.each<[string, SlackThread, string, RegExp]>([
  ["a thread", BILLING_THREAD, "Reply in the thread", /^Replies go to the thread\. /],
  ["a channel", { ...BILLING_THREAD, reply_to: "channel" }, "Reply in billing", /^Replies go to the channel, billing\. /],
  ["a DM", ANN_DM, "Reply to ann", /^Replies go to the DM with ann\. /],
])("replies to %s say where they go", (_, thread, reply, replies) => {
  backend(slackAnswers(true));
  render(<SlackReply thread={thread} />);
  expect(placeholder()).toBe(reply);
  render(<SlackView thread={thread} messages={[]} projects={[]} />);
  expect(about()).toMatch(replies);
});
