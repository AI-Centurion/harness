import { Channel, invoke, isRemote } from "../transport";
import { link } from "./macLink";

export type FollowStream = { send(message: object): void; end(): void };
type OnMessage = (message: Record<string, unknown>) => void;

// Joins chat `chat`'s follow session (src-tauri/src/follow.rs): what the others do goes to `onMessage`. `onEnd` runs
// once if the Mac ends it, with the error when the Mac refused it, or if the connection is lost; not after `end`.
export function openFollowStream(chat: number, onMessage: OnMessage, onEnd: (refused?: string) => void): FollowStream {
  return isRemote ? tunnelStream(chat, onMessage, onEnd) : windowStream(chat, onMessage, onEnd);
}

function tunnelStream(chat: number, onMessage: OnMessage, onEnd: (refused?: string) => void): FollowStream {
  let over = false;
  const finish = (refused?: string) => {
    if (over) return;
    over = true;
    onEnd(refused);
  };
  const stream = link().stream({ op: "follow", chat }, undefined, (header) => (header.error ? finish(String(header.error)) : over || onMessage(header)), () => finish());
  return {
    send: (message) => stream.send(message),
    end() {
      over = true;
      stream.end();
    },
  };
}

function windowStream(chat: number, onMessage: OnMessage, onEnd: (refused?: string) => void): FollowStream {
  let over = false;
  const messages = new Channel<Record<string, unknown>>();
  messages.onmessage = (message) => over || onMessage(message);
  const joined = invoke<number>("join_follow_session", { chat, onMessage: messages });
  joined.catch((e) => over || onEnd(String(e)));
  // Each call after the last one ended, as Tauri may otherwise run them in another order.
  let last: Promise<unknown> = joined;
  const call = (cmd: string, args: object = {}) => {
    last = last.then(async () => invoke(cmd, { chat, person: await joined, ...args })).catch(() => {});
  };
  return {
    send: (message) => call("send_to_follow_session", { message }),
    end() {
      over = true;
      call("leave_follow_session");
    },
  };
}
