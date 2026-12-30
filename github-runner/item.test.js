import { mkdtempSync, readFileSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { describe, expect, it, vi } from "vitest";
import { parse, unanswered } from "./item-command.js";
import { ITEM_REQUESTS, itemRequests, OPEN_BOXES, TICK } from "./item.js";
import { ask } from "./requests.js";

const TICK_USAGE = 'Usage: harness-command item tick <number> "<box text>"';
const OPEN_BOXES_USAGE = "Usage: harness-command item open-boxes <number>";

describe("the arguments of harness-command item on a runner", () => {
  it("takes tick with a number and a box, and open-boxes with a number, the number as written", () => {
    expect(parse(["tick", "T12", "Add the line"])).toEqual({ verb: "tick", number: "T12", text: "Add the line" });
    expect(parse(["open-boxes", "#12"])).toEqual({ verb: "open-boxes", number: "#12" });
  });

  it("gives the Mac's usage for the wrong number of words, and both for another verb", () => {
    for (const args of [["tick"], ["tick", "1"], ["tick", "1", "a", "b"]]) expect(() => parse(args)).toThrow(new Error(TICK_USAGE));
    for (const args of [["open-boxes"], ["open-boxes", "1", "2"]]) expect(() => parse(args)).toThrow(new Error(OPEN_BOXES_USAGE));
    for (const args of [[], ["show", "1"]]) expect(() => parse(args)).toThrow(new Error(`${TICK_USAGE}\n${OPEN_BOXES_USAGE}`));
  });

  it("says, when the Mac does not answer a tick, how to see whether it happened", async () => {
    expect(unanswered({ verb: "tick", number: "12" })).toMatch(/^The Mac did not answer within 60 seconds.*`harness-command item open-boxes 12` to see/);
    expect(unanswered({ verb: "open-boxes", number: "12" })).toMatch(/Try again later\.$/);
    const requests = mkdtempSync(join(tmpdir(), "item-ask-"));
    await expect(ask(requests, { verb: "tick" }, { longest: 10, unanswered: "No answer." })).rejects.toThrow("No answer.");
  });
});

describe("a request about the brief's boxes", () => {
  const setUp = () => {
    const folder = mkdtempSync(join(tmpdir(), "item-"));
    const requests = itemRequests(folder);
    const answer = join(folder, ITEM_REQUESTS, "r.answer");
    // Gives back the header sent to the Mac, once it is sent.
    const ask = async (request, send, macKnows = true) => {
      writeFileSync(join(folder, ITEM_REQUESTS, "r.request"), JSON.stringify(request));
      requests.takeRequests(send, macKnows);
      if (macKnows) return vi.waitFor(() => send.mock.calls[0][0]);
    };
    const answered = () => vi.waitFor(() => JSON.parse(readFileSync(answer, "utf8")));
    return { folder, requests, ask, answered };
  };

  it("ticks: goes to the Mac with the number and the box, and the Mac's empty answer comes back", async () => {
    const { requests, ask, answered } = setUp();
    const header = await ask({ verb: "tick", number: "T12", text: "Add it" }, vi.fn());
    expect(header).toEqual({ op: TICK, id: expect.any(String), item: "T12", box: "Add it" });
    requests.answered({ id: header.id, said: "" });
    expect(await answered()).toEqual({ said: "" });
  });

  it("lists: goes to the Mac with the number, and the open boxes come back", async () => {
    const { requests, ask, answered } = setUp();
    const header = await ask({ verb: "open-boxes", number: "12" }, vi.fn());
    expect(header).toEqual({ op: OPEN_BOXES, id: expect.any(String), item: "12" });
    requests.answered({ id: header.id, said: "First box\nSecond box" });
    expect(await answered()).toEqual({ said: "First box\nSecond box" });
  });

  it("gives back the Mac's refusal of another item's number", async () => {
    const { requests, ask, answered } = setUp();
    const { id } = await ask({ verb: "tick", number: "13", text: "Add it" }, vi.fn());
    requests.answered({ id, failed: "Item 13 is not the item you work on, which is 12." });
    expect(await answered()).toEqual({ failed: "Item 13 is not the item you work on, which is 12." });
  });

  it("fails when the connection drops before the Mac answers, saying how to see whether the box was ticked", async () => {
    const { requests, ask, answered } = setUp();
    await ask({ verb: "tick", number: "12", text: "Add it" }, vi.fn());
    requests.dropped();
    expect((await answered()).failed).toMatch(/^The connection to the Mac dropped.*item open-boxes/);
  });

  it("takes a folder already made, and ignores an answer to no request, as after a dropped connection", async () => {
    const { folder, requests, ask, answered } = setUp();
    expect(() => itemRequests(folder)).not.toThrow();
    const { id } = await ask({ verb: "open-boxes", number: "12" }, vi.fn());
    for (const late of [{ id: "gone", said: "x" }, { id: "gone", failed: "x" }]) expect(() => requests.answered(late)).not.toThrow();
    requests.answered({ id, said: "First box" });
    expect(await answered()).toEqual({ said: "First box" });
  });

  it("sends nothing to a Mac whose Harness is too old", async () => {
    const { ask, answered } = setUp();
    const send = vi.fn();
    await ask({ verb: "open-boxes", number: "12" }, send, false);
    expect((await answered()).failed).toMatch(/^The Harness app on the Mac is too old to list or tick/);
    expect(send).not.toHaveBeenCalled();
  });
});
