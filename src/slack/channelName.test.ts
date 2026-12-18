import { expect, test } from "vitest";
import { SLACK_THREADS } from "../mock/slack";
import { channelName } from "./channelName";

test("a channel's name drops its leading #; a DM's stays as it is", () => {
  expect(channelName(SLACK_THREADS[0])).toBe("billing");
  expect(channelName({ ...SLACK_THREADS[0], channel_name: "#a#b" })).toBe("a#b");
  expect(channelName(SLACK_THREADS[1])).toBe("DM with ann");
});
