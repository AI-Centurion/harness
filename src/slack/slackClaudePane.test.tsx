import { fireEvent, screen } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { chat, stub } from "../chat/chat.helpers";
import { SLACK_THREADS } from "../mock/slack";
import { AGENT_LINK_EVENT } from "../util";

const [BILLING, ANN_DM, LAUNCH] = SLACK_THREADS;
const opened = vi.fn();
beforeEach(() => addEventListener(AGENT_LINK_EVENT, opened));
afterEach(() => (removeEventListener(AGENT_LINK_EVENT, opened), opened.mockClear()));
const openedItems = () => opened.mock.calls.map(([e]) => (e as CustomEvent).detail.item);

const collaborateOn = (current: (typeof SLACK_THREADS)[number] | null, showing = true) => stub({ showing, slack: { ...stub().slack, threads: SLACK_THREADS, current } });

test("Collaborate showing a Slack conversation with a Claude opens that Claude in the main pane, and again on a click inside it", () => {
  chat(collaborateOn(LAUNCH));
  expect(openedItems()).toEqual([LAUNCH.agent_item]);
  fireEvent.mouseDown(screen.getByRole("tab", { name: "launch" }));
  fireEvent.mouseDown(document.querySelector(".slack-messages")!);
  expect(openedItems()).toEqual([LAUNCH.agent_item, LAUNCH.agent_item, LAUNCH.agent_item]);
});

test("Collaborate opening on the conversation, or picking it, opens its Claude", () => {
  chat(collaborateOn(LAUNCH, false)).unmount();
  chat(collaborateOn(BILLING)).unmount();
  expect(openedItems()).toEqual([]);
  chat(collaborateOn(LAUNCH));
  expect(openedItems()).toEqual([LAUNCH.agent_item]);
});

test("a conversation without a Claude, or a chat tab, leaves the main pane as it is", () => {
  const dm = chat(collaborateOn(ANN_DM));
  fireEvent.mouseDown(document.querySelector(".slack-messages")!);
  dm.unmount();
  chat(collaborateOn(null));
  fireEvent.mouseDown(screen.getByRole("region", { name: "Collaborate" }));
  expect(openedItems()).toEqual([]);
});
