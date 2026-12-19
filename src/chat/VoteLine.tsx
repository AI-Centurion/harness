import { type ReactNode } from "react";
import { type ChatMessage } from "./types";
import { hhmm, votes } from "./format";

// A closed vote's result: the question, then a bar per choice (most votes first, longest bar for the leader) with its count and, beneath, who chose it, then who did not vote.
export function VoteLine({ m, name, firstUnread }: { m: ChatMessage; name: ReactNode; firstUnread: boolean }) {
  const v = m.vote;
  const tallies = v ? [...v.tallies].sort((a, b) => b.voters.length - a.voters.length) : [];
  const most = tallies[0]?.voters.length || 1;
  return (
    <li className="chat-line chat-vote" data-first-unread={firstUnread || undefined}>
      <div className="chat-meta">
        {name} <span>vote result · {v?.timed_out ? "time ran out" : "everyone voted"}</span> <time dateTime={m.at}>{hhmm(m.at)}</time>
      </div>
      {v && (
        <>
          <p className="vote-question">{v.question}</p>
          <ul className="vote-tallies">
            {tallies.map((t) => (
              <li key={t.choice}>
                <div className="vote-row">
                  <span className="vote-choice">{t.choice}</span>
                  <span className="vote-bar" aria-hidden="true">
                    <span className="vote-bar-fill" style={{ width: `${(t.voters.length / most) * 100}%` }} />
                  </span>
                  <span className="vote-count">{votes(t.voters.length)}</span>
                </div>
                {t.voters.length > 0 && <p className="vote-voters muted">{t.voters.join(", ")}</p>}
              </li>
            ))}
          </ul>
          {v.missed.length > 0 && <p className="vote-missed muted">Did not vote: {v.missed.join(", ")}</p>}
        </>
      )}
    </li>
  );
}
