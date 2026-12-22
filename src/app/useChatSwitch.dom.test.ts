// The project a chat's view names (useChatSwitch.ts); the switches themselves are tested through App (App.test.tsx).
import { expect, test } from "vitest";
import { makeItem } from "../mock/fixtures";
import { chatViewProject } from "./useChatSwitch";

test("a chat's view names its project by id, by the queue item's project, and not for a pull request or archived item", () => {
  const queue = [makeItem({ id: 8, project_id: "p3" })];
  expect(chatViewProject({ kind: "project", key: "p1" }, queue)).toBe("p1");
  expect(chatViewProject({ kind: "metrics", key: "p2" }, queue)).toBe("p2");
  expect(chatViewProject({ kind: "brief", key: "8" }, queue)).toBe("p3");
  expect(chatViewProject({ kind: "brief", key: "9" }, queue)).toBeNull();
  expect(chatViewProject({ kind: "pr", key: "/p1#7" }, queue)).toBeNull();
  expect(chatViewProject({ kind: "archived", key: "8" }, queue)).toBeNull();
});
