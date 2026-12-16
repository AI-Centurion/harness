import { type QueueCall, type QueueItem } from "../util";

// An item waiting on its checks: marked done or failed by hand, or sent back to the queue.
export function ChecksButtons({ item, call, busy }: { item: QueueItem; call: QueueCall; busy: boolean }) {
  const leave = (to: string) => call("leave_checks", { id: item.id, to });
  return (
    <>
      <button disabled={busy} onClick={() => leave("done")}>Mark done</button>
      <button disabled={busy} onClick={() => leave("failed")}>Mark failed</button>
      <button disabled={busy} onClick={() => leave("queued")}>Back to queue</button>
    </>
  );
}
