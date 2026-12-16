import { type QueueItem } from "../util";

// The changes the user asked for and the worker's report, each where there is one.
export function ItemReports({ item }: { item: QueueItem }) {
  return (
    <>
      {item.note && (
        <>
          <h3>Changes asked for</h3>
          <p className="brief-text">{item.note}</p>
        </>
      )}
      {item.worker_report && (
        <>
          <h3>The worker's report</h3>
          <p className="brief-text">{item.worker_report}</p>
        </>
      )}
    </>
  );
}
