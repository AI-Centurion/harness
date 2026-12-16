import { VoteIcon } from "../icons";
import { type ChatMessage, type OpenVote } from "./types";
import { hhmm, looksLikeQuestion } from "./format";
import { showVote } from "./voteEvent";

// A question line's vote: while one is open, when it ends and, for whoever has not voted, a button to vote; else, on a
// line that asks something, the icon that puts it to a vote.
export function LineVote({ m, vote, login, onStart }: { m: ChatMessage; vote: OpenVote | undefined; login: string; onStart: () => void }) {
  if (vote)
    return (
      <span className="chat-vote-open">
        Voting until {hhmm(vote.ends_at)}
        {!vote.voted.includes(login) && (
          <button type="button" onClick={() => showVote(vote.id)}>
            Vote
          </button>
        )}
      </span>
    );
  if (!looksLikeQuestion(m.text)) return null;
  return (
    <button type="button" className="chat-vote-start" title="Click to put this question to a vote" aria-label="Put this question to a vote" onClick={onStart}>
      <VoteIcon />
    </button>
  );
}
