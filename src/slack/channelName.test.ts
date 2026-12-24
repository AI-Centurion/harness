import { expect, test } from "vitest";
import { SLACK_THREADS } from "../mock/slack";
import { channelName, conversationName, tabName } from "./channelName";

test("a channel's name drops its leading #; a DM's is the other person", () => {
  expect(channelName(SLACK_THREADS[0])).toBe("billing");
  expect(channelName({ ...SLACK_THREADS[0], channel_name: "#a#b" })).toBe("a#b");
  expect(channelName(SLACK_THREADS[1])).toBe("ann");
});

test("a DM named before DMs were named for the people shows only the people", () => {
  expect(channelName({ ...SLACK_THREADS[1], channel_name: "DM with ann" })).toBe("ann");
  expect(channelName({ ...SLACK_THREADS[1], channel_name: "Group DM with ann, bob" })).toBe("ann, bob");
});

test("a sentence names a channel as it is and a DM as the DM with the people", () => {
  expect(conversationName(SLACK_THREADS[0])).toBe("#billing");
  expect(conversationName(SLACK_THREADS[1])).toBe("the DM with ann");
});

test("a DM's thread tab says it is the thread; a channel's thread tab and a DM's main tab name only the conversation", () => {
  expect(tabName({ ...SLACK_THREADS[1], in_thread: true, reply_to: "thread" })).toBe("ann · thread");
  expect(tabName(SLACK_THREADS[1])).toBe("ann");
  expect(tabName(SLACK_THREADS[0])).toBe("billing");
});
