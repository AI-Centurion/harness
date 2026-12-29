import { expect, test } from "vitest";
import { SLACK_THREADS } from "../mock/slack";
import { senderToIgnore } from "./senderToIgnore";

const [BILLING_THREAD, ANN_DM] = SLACK_THREADS;
const message = (user: string, name: string, mention: boolean) => ({ ts: "1.0", user, name, text: "hi", mention, files: [], forwarded: [] });

test("a direct message with one app or person offers whom it is with", () => {
  expect(senderToIgnore({ ...ANN_DM, channel_name: "Google Calendar" }, [])).toBe("Google Calendar");
});

test("elsewhere the sender of the first message that calls on the user, named by Slack, is offered", () => {
  const messages = [message("U1", "ann", false), message("", "A bot", true), message("U2", "bob", true)];
  expect(senderToIgnore(BILLING_THREAD, messages)).toBe("bob");
  expect(senderToIgnore({ ...ANN_DM, channel: "G1", channel_name: "ann, bob" }, messages)).toBe("bob");
  expect(senderToIgnore(BILLING_THREAD, [message("U1", "ann", false)])).toBeNull();
  expect(senderToIgnore(BILLING_THREAD, [message("U3", "", true)]), "no button named only Ignore").toBeNull();
});
