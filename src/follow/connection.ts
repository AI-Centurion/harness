import { type FollowStream, openFollowStream } from "../transport/followStream";
import { type FromMac } from "./messages";

const RETRY_MS = 3000;
// The Mac takes 40 seconds without a message for a lost connection (src-tauri/src/remote/follow.rs).
const ALIVE_MS = 15_000;

export type Connection = { send(message: object): void; close(): void };

// Keeps chat `chat`'s follow session open until closed, joining again after a lost connection, which `onLost` hears of
// first. While `busy` (this person presents or follows), it tells the Mac this page is still there.
export function connect(chat: number, onMessage: (message: FromMac) => void, onLost: () => void, busy: () => boolean): Connection {
  let stream: FollowStream | null = null;
  let retry: ReturnType<typeof setTimeout> | undefined;
  const open = () => {
    stream = openFollowStream(chat, onMessage, (refused) => {
      stream = null;
      onLost();
      if (refused === undefined) retry = setTimeout(open, RETRY_MS);
    });
  };
  open();
  const alive = setInterval(() => busy() && stream?.send({ op: "alive" }), ALIVE_MS);
  return {
    send: (message) => stream?.send(message),
    close() {
      clearTimeout(retry);
      clearInterval(alive);
      stream?.end();
      stream = null;
    },
  };
}
