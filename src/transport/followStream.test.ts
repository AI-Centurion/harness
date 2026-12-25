import { afterEach, beforeEach, expect, test, vi } from "vitest";

const mac = vi.hoisted(() => ({ isRemote: false, invoke: vi.fn(), stream: vi.fn() }));
vi.mock("../transport", () => ({
  Channel: class {
    onmessage = () => {};
  },
  invoke: mac.invoke,
  get isRemote() {
    return mac.isRemote;
  },
}));
vi.mock("./macLink", () => ({ link: () => ({ stream: mac.stream }) }));

import { openFollowStream } from "./followStream";

const [onMessage, onEnd] = [vi.fn(), vi.fn()];
const settle = () => new Promise((done) => setTimeout(done));

beforeEach(() => void mac.invoke.mockResolvedValue(7));
afterEach(() => void vi.resetAllMocks());

test("the Mac's window joins, sends in order and leaves", async () => {
  mac.isRemote = false;
  const stream = openFollowStream(4, onMessage, onEnd);
  stream.send({ op: "follow" });
  const { onMessage: channel } = mac.invoke.mock.calls[0][1];
  channel.onmessage({ hidden: true });
  stream.end();
  channel.onmessage({ hidden: true });
  await settle();
  expect(onMessage).toHaveBeenCalledOnce();
  expect(mac.invoke.mock.calls.slice(1)).toEqual([
    ["send_to_follow_session", { chat: 4, person: 7, message: { op: "follow" } }],
    ["leave_follow_session", { chat: 4, person: 7 }],
  ]);
  expect(onEnd).not.toHaveBeenCalled();
});

test("the Mac's window hears that joining was refused", async () => {
  mac.isRemote = false;
  mac.invoke.mockRejectedValue("no such chat");
  openFollowStream(4, onMessage, onEnd);
  await settle();
  expect(onEnd).toHaveBeenCalledWith("no such chat");
});

test("a phone or an invited person joins over the tunnel and hears once that it ended", () => {
  mac.isRemote = true;
  const tunnel = { send: vi.fn(), end: vi.fn() };
  mac.stream.mockReturnValue(tunnel);
  const stream = openFollowStream(4, onMessage, onEnd);
  const [request, , onHeader, onClosed] = mac.stream.mock.calls[0];
  expect(request).toEqual({ op: "follow", chat: 4 });
  onHeader({ hidden: true });
  expect(onMessage).toHaveBeenCalledWith({ hidden: true });
  stream.send({ op: "alive" });
  expect(tunnel.send).toHaveBeenCalledWith({ op: "alive" });
  onHeader({ error: "refused" });
  onClosed();
  expect(onEnd.mock.calls).toEqual([["refused"]]);
  stream.end();
  expect(tunnel.end).toHaveBeenCalled();
});
