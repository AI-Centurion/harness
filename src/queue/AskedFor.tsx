import { type QueueItem } from "../util";
import { Markdown } from "../markdown";
import { QueueImage } from "./QueueImage";

// What the user, or the conversation that added the item, asked for: its text and images.
export function AskedFor({ item }: { item: QueueItem }) {
  return (
    <>
      <h3>{item.added_by ? "What a conversation added" : "What you asked for"}</h3>
      {item.added_by && <p className="muted">Added without asking you, by the conversation “{item.added_by}”.</p>}
      {item.text && <Markdown text={item.text} />}
      {item.images.length > 0 && (
        <div className="brief-images">
          {item.images.map((p, n) => (
            <QueueImage key={p} path={p} n={n + 1} />
          ))}
        </div>
      )}
    </>
  );
}
