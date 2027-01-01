// Which Collaborate tab the queue and the main pane keep to.
import { expect, test } from "vitest";
import { NO_CHATS } from "../chat";
import { stub } from "../chat/chat.helpers";
import { COMMENT_THREADS } from "../mock/comments";
import { SLACK_THREADS } from "../mock/slack";
import { openTab } from "./openTab";

const slack = (current: (typeof SLACK_THREADS)[number] | null) => ({ ...stub().slack, threads: SLACK_THREADS, current });

test("a shown chat's tab keeps to its projects; a comment tab, a hidden pane or unread chats keep to none", () => {
  const chat = openTab(stub(), false);
  expect([chat?.key, chat?.slackClaudeItem]).toEqual([stub().current?.id, null]);
  expect(openTab(stub({ comments: { ...stub().comments, current: COMMENT_THREADS[0] } }), false)).toBeNull();
  expect(openTab(stub({ showing: false }), false)).toBeNull();
  expect(openTab(stub({ showing: false }), true)?.key).toBe(stub().current?.id);
  expect(openTab(stub({ list: NO_CHATS }), true)).toBeNull();
  expect(openTab(stub({ chatsOn: false }), false)).toBeNull();
});

test("a Slack tab keeps to its projects and its Slack Claude's item, among the open Slack tabs", () => {
  const [thread] = SLACK_THREADS;
  const tab = openTab(stub({ slack: slack(thread) }), false);
  expect(tab).toEqual({
    key: `slack:${thread.id}`,
    all: false,
    projects: thread.projects,
    view: null,
    slackClaudeItem: thread.agent_item,
    openTabsOfKind: SLACK_THREADS.map((t) => ({ id: `slack:${t.id}` })),
  });
});
