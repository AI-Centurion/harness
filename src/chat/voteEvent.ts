// A question line's Vote button asks VotePopup to show that vote again after Not now.
export const VOTE_EVENT = "harness-vote";
export const showVote = (id: number) => dispatchEvent(new CustomEvent(VOTE_EVENT, { detail: id }));
