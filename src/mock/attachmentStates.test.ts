// `?attachments=` picks one of the attach mockup's states, and only a known one.
import { expect, test } from "vitest";
import { attachmentStateAnswers, attachmentStateFrom } from "./attachmentStates";

test("a known state is picked from the address, and anything else picks none", () => {
  expect(["?attachments=not-added", "?messaging&attachments=drop", "?attachments=nonsense", ""].map(attachmentStateFrom)).toEqual(["not-added", "drop", null, null]);
});

test("only while sending do the sends never answer", () => {
  expect(Object.keys(attachmentStateAnswers("sending"))).toEqual(["send_inbox_file", "send_inbox_message"]);
  expect(attachmentStateAnswers("sent")).toEqual({});
});
