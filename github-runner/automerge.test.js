import { mkdtempSync, readFileSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { describe, expect, it, vi } from "vitest";
import { parse } from "./automerge-command.js";
import { AUTOMERGE_REQUESTS, automergeRequests, STOP } from "./automerge.js";

const USAGE = 'Usage: harness-command automerge stop "<why>"';

describe("the arguments of harness-command automerge on a runner", () => {
  it("takes stop with one reason", () => {
    expect(parse(["stop", "Which colour?"])).toEqual({ reason: "Which colour?" });
  });

  it("refuses anything else, and an empty reason", () => {
    for (const args of [[], ["stop"], ["start", "x"], ["stop", "a", "b"]]) expect(() => parse(args)).toThrow(new Error(USAGE));
    expect(() => parse(["stop", " "])).toThrow(/^Say why automerge stops/);
  });
});

describe("a request to stop automerge", () => {
  const setUp = () => {
    const folder = mkdtempSync(join(tmpdir(), "automerge-"));
    const requests = automergeRequests(folder);
    const answer = join(folder, AUTOMERGE_REQUESTS, "r.answer");
    // Gives back the header sent to the Mac, once it is sent.
    const ask = async (send, macKnows = true) => {
      writeFileSync(join(folder, AUTOMERGE_REQUESTS, "r.request"), JSON.stringify({ reason: "Why", item: 7 }));
      requests.takeRequests(send, macKnows);
      if (macKnows) return vi.waitFor(() => send.mock.calls[0][0]);
    };
    const answered = () => vi.waitFor(() => JSON.parse(readFileSync(answer, "utf8")));
    return { requests, ask, answered };
  };

  it("goes to the Mac with the reason only, and the Mac's answer comes back", async () => {
    const { requests, ask, answered } = setUp();
    const header = await ask(vi.fn());
    expect(header).toEqual({ op: STOP, id: expect.any(String), reason: "Why" });
    requests.answered({ id: header.id, said: "Stopped." });
    expect(await answered()).toEqual({ said: "Stopped." });
  });

  it("gives back the Mac's error", async () => {
    const { requests, ask, answered } = setUp();
    const { id } = await ask(vi.fn());
    requests.answered({ id, failed: "GitHub refused." });
    expect(await answered()).toEqual({ failed: "GitHub refused." });
  });

  it("fails when the connection drops before the Mac answers, or the Mac's Harness is too old", async () => {
    const { requests, ask, answered } = setUp();
    await ask(vi.fn());
    requests.dropped();
    expect((await answered()).failed).toMatch(/^The connection to the Mac dropped/);
    const old = setUp();
    const send = vi.fn();
    await old.ask(send, false);
    expect((await old.answered()).failed).toMatch(/too old/);
    expect(send).not.toHaveBeenCalled();
  });
});
