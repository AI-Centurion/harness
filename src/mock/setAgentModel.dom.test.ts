import { expect, test } from "vitest";
import { mockBackEnd } from "./ipc";
import { scenarioFrom } from "./scenarios";
import type { QueueItem } from "../util/queueTypes";

test("set_agent_model saves the model on the item whose agent runs in the pane", async () => {
  const send = mockBackEnd(scenarioFrom("?scenario=busy-queue"));
  await send("set_agent_model", { pane: "json:sly-newt", model: "sonnet" });
  const items = (await send("list_all_queue")) as QueueItem[];
  expect(items.find((i) => i.worker_pane === "json:sly-newt")?.model).toBe("sonnet");
});
