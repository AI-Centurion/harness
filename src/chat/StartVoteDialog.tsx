import { type FormEvent, useEffect, useRef, useState } from "react";
import { type ChatMessage } from "./types";
import { useDialogCall } from "./useDialogCall";

// The most choices a vote offers and its longest time limit in minutes (db/shared.rs MAX_CHOICES, MAX_VOTE_MINUTES).
const MAX_CHOICES = 10;
const MAX_VOTE_MINUTES = 24 * 60;

// The question put to a vote, its choices, which start as two empty rows, and the time limit. It stays open with the
// error when the vote cannot start.
export function StartVoteDialog({ m, onStarted, onClose }: { m: ChatMessage; onStarted: () => void; onClose: () => void }) {
  const dialog = useRef<HTMLDialogElement>(null);
  const [choices, setChoices] = useState(["", ""]);
  const [minutes, setMinutes] = useState("5");
  const { busy, error, call } = useDialogCall(dialog, onStarted);
  useEffect(() => dialog.current?.showModal(), []);
  const ready = choices.every((c) => c.trim()) && Number(minutes) >= 1;
  function start(e: FormEvent) {
    e.preventDefault();
    call("start_vote", { chat: m.chat_id, messageId: m.id, choices, minutes: Number(minutes) });
  }
  return (
    <dialog ref={dialog} className="connect vote-start" aria-labelledby="vote-start-title" onClose={onClose}>
      <form onSubmit={start}>
        <h2 id="vote-start-title">Put this question to a vote</h2>
        <p className="vote-question">{m.text}</p>
        <fieldset className="vote-choices">
          <legend>Choices</legend>
          {choices.map((c, i) => (
            <div key={i} className="vote-choice-row">
              <input aria-label={`Choice ${i + 1}`} value={c} onChange={(e) => setChoices(choices.map((old, j) => (j === i ? e.target.value : old)))} />
              <button type="button" aria-label={`Remove choice ${i + 1}`} disabled={choices.length <= 2} onClick={() => setChoices(choices.filter((_, j) => j !== i))}>
                ×
              </button>
            </div>
          ))}
          <button type="button" className="vote-add" disabled={choices.length >= MAX_CHOICES} onClick={() => setChoices([...choices, ""])}>
            Add a choice
          </button>
        </fieldset>
        <label className="vote-minutes">
          Time limit
          <input type="number" min={1} max={MAX_VOTE_MINUTES} value={minutes} onChange={(e) => setMinutes(e.target.value)} />
          minutes
        </label>
        {error && (
          <p className="chat-error" role="alert">
            {error}
          </p>
        )}
        <div className="settings-row settings-actions">
          <button type="button" className="close" onClick={() => dialog.current?.close()}>
            Cancel
          </button>
          <button className="close" data-primary disabled={busy || !ready}>
            {busy ? "Starting…" : "Start vote"}
          </button>
        </div>
      </form>
    </dialog>
  );
}
