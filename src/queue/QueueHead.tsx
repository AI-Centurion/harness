import { newShortcut } from "../app/newShortcut";
import { PauseIcon, PlayIcon } from "../icons";

// The queue's title, New item, with its keyboard shortcut when `showShortcut`, and Pause or Resume, disabled while a
// command runs on the project (`busy`).
export function QueueHead({ paused, busy, onPause, onNewItem, showShortcut }: { paused: boolean; busy: boolean; onPause: () => void; onNewItem: () => void; showShortcut: boolean }) {
  const pause = paused ? "Resume the queue" : "Pause the queue";
  return (
    <div className="queue-head" data-tauri-drag-region>
      <h2>Queue</h2>
      <button className="queue-new" title={`Add an item to the project's queue. (${newShortcut(false)})`} onClick={onNewItem}>
        New item
        {showShortcut && <span className="shortcut-hint" aria-hidden="true">{newShortcut(false)}</span>}
      </button>
      <span className="queue-badges">
        <button className="queue-brief" aria-label={pause} title={pause} aria-pressed={paused} disabled={busy} onClick={onPause}>
          {paused ? <PlayIcon /> : <PauseIcon />}
        </button>
      </span>
    </div>
  );
}
