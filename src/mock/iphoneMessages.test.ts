// iPhone Messages in the mock: its chats show once connected, and with access missing, connecting waits for it.
import { expect, test } from "vitest";
import { inboxAnswersWith } from "./inbox";

const iphoneChats = (answers: ReturnType<typeof inboxAnswersWith>) => answers.inbox_conversations().filter((c) => c.service === "iphone_messages");

test("a connected account has a one-to-one chat and a group with a photo", () => {
  const on = inboxAnswersWith(true);
  const [anna, group] = iphoneChats(on);
  expect([anna.group, group.group]).toEqual([false, true]);
  expect(on.inbox_messages({ conversation: group.id }).some((m) => m.kind === "image")).toBe(true);
  expect(on.inbox_attachment()).toMatch(/^data:image\/svg\+xml,/);
  expect(on.iphone_messages_status()).toMatchObject({ state: "connected", missing_access: null });
});

test("with Full Disk Access missing, connecting waits until System Settings is opened", () => {
  const on = inboxAnswersWith(true, true);
  expect(on.iphone_messages_status()).toMatchObject({ state: "unlinked", missing_access: "full_disk_access" });
  expect(iphoneChats(on)).toEqual([]);
  on.link_iphone_messages();
  expect(on.iphone_messages_status().state).toBe("unlinked");
  on.open_iphone_messages_access();
  on.link_iphone_messages();
  expect(on.iphone_messages_status()).toMatchObject({ state: "connected", missing_access: null });
  expect(iphoneChats(on)).toHaveLength(2);
  on.unlink_iphone_messages();
  expect(iphoneChats(on)).toEqual([]);
});
