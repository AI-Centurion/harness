#!/bin/sh
# harness-command comment reply <reply id> "<text>" [--resolve]: posts <text> as a worker's reply on a pull request,
# with the hidden marker harness-core git/pr_comments.rs `REPLY_MARKER` at its end, so Harness does not take it for a new comment.
# <reply id> is a review thread's id (PRRT_...), which gets the reply in the thread and, with --resolve, is resolved;
# or a review's or conversation comment's id, which has no thread: the reply is a new comment that links to it.
# The Mac runs it too (harness-core cli/comment_reply.rs). Needs only gh.
set -eu
usage='Usage: harness-command comment reply <reply id> "<text>" [--resolve]'
id='' text='' resolve=''
for arg in "$@"; do
  case "$arg" in
    --resolve) resolve=1 ;;
    *)
      if [ -z "$id" ]; then id=$arg
      elif [ -z "$text" ]; then text=$arg
      else echo "$usage" >&2; exit 1
      fi
      ;;
  esac
done
if [ -z "$id" ] || [ -z "$text" ]; then
  echo "$usage" >&2
  exit 1
fi
marker='<!-- harness-reply -->'
found=$(gh api graphql -f id="$id" -f query='query($id: ID!) { node(id: $id) { __typename
  ... on IssueComment { url issue { id } } ... on PullRequestReview { url pullRequest { id } } } }' \
  --jq '.data.node | [.__typename // "", .url // "", .issue.id // .pullRequest.id // ""] | @tsv') || {
  echo "GitHub has no review thread, review or comment with the id $id." >&2
  exit 1
}
tab=$(printf '\t')
IFS=$tab read -r kind url subject <<EOF
$found
EOF
case "$kind" in
  PullRequestReviewThread)
    gh api graphql -f thread="$id" -f body="$text

$marker" -f query='mutation($thread: ID!, $body: String!) {
  addPullRequestReviewThreadReply(input: {pullRequestReviewThreadId: $thread, body: $body}) { comment { url } } }' \
      --jq '.data.addPullRequestReviewThreadReply.comment.url'
    if [ -n "$resolve" ]; then
      gh api graphql -f thread="$id" -f query='mutation($thread: ID!) { resolveReviewThread(input: {threadId: $thread}) { thread { isResolved } } }' >/dev/null
      echo "Resolved the thread."
    fi
    ;;
  IssueComment|PullRequestReview)
    gh api graphql -f subject="$subject" -f body="Reply to $url:

$text

$marker" -f query='mutation($subject: ID!, $body: String!) {
  addComment(input: {subjectId: $subject, body: $body}) { commentEdge { node { url } } } }' \
      --jq '.data.addComment.commentEdge.node.url'
    if [ -n "$resolve" ]; then
      echo "A review or conversation comment has no thread, so there was nothing to resolve."
    fi
    ;;
  *)
    echo "$id is not a review thread, review or conversation comment: reply to the id the message gave." >&2
    exit 1
    ;;
esac
