// The mock's WhatsApp conversations show only when WhatsApp is on, as in the app.
import { expect, test } from "vitest";
import { inboxAnswers, inboxAnswersWith } from "./inbox";

test("WhatsApp's conversations are there only when it is on", () => {
  const on = inboxAnswersWith(true);
  expect([on.whatsapp_enabled(), on.inbox_conversations()]).toEqual([true, inboxAnswers.inbox_conversations()]);
  const off = inboxAnswersWith(false);
  expect([off.whatsapp_enabled(), off.inbox_conversations()]).toEqual([false, []]);
});
