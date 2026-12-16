import { useEffect, useRef } from "react";
import { type OpenVote } from "./types";
import { hhmm } from "./format";
import { useDialogCall } from "./useDialogCall";

export function VoteDialog({ chat, vote, onVoted, onClose }: { chat: number; vote: OpenVote; onVoted: () => void; onClose: () => void }) {
  const dialog = useRef<HTMLDialogElement>(null);
  const { busy, error, call } = useDialogCall(dialog, onVoted);
  useEffect(() => dialog.current?.showModal(), []);
  const cast = (choice: string) => call("cast_vote", { chat, voteId: vote.id, choice });
  return (
    <dialog ref={dialog} className="connect vote-popup" aria-labelledby="vote-title" onClose={onClose}>
      <h2 id="vote-title">{vote.name} asks you to vote</h2>
      <p className="vote-question">{vote.question}</p>
      <div className="vote-buttons">
        {vote.choices.map((choice) => (
          <button key={choice} type="button" disabled={busy} onClick={() => cast(choice)}>
            {choice}
          </button>
        ))}
      </div>
      <p className="muted">The vote ends at {hhmm(vote.ends_at)}, or once everyone has voted.</p>
      {error && (
        <p className="chat-error" role="alert">
          {error}
        </p>
      )}
      <div className="settings-row settings-actions">
        <button type="button" className="close" disabled={busy} onClick={() => dialog.current?.close()}>
          Not now
        </button>
      </div>
    </dialog>
  );
}
