// The mock's conversations show only when messaging is on, as in the app.
import { expect, test } from "vitest";
import { inboxAnswers, inboxAnswersWith } from "./inbox";

test("conversations are there only when it is on", () => {
  const on = inboxAnswersWith(true);
  expect([on.messaging_enabled(), on.inbox_conversations()]).toEqual([true, inboxAnswers.inbox_conversations()]);
  const off = inboxAnswersWith(false);
  expect([off.messaging_enabled(), off.inbox_conversations()]).toEqual([false, []]);
});
