// A Jira issue, GitHub issue or GitHub pull request that involves the user, with a tab in Collaborate
// (harness-core/src/db/comment_threads.rs). `unread`: its comments from others after `read_at`.
export type CommentThread = {
  id: number;
  source: "jira" | "github";
  // The Jira project key, or the repository as owner/name.
  place: string;
  // The Jira issue key, or the GitHub issue or pull request number.
  item: string;
  kind: "issue" | "pull_request";
  title: string;
  url: string;
  // The Harness project it was found through.
  project: string;
  unread: number;
  read_at: string | null;
  last_comment_at: string | null;
};

// One comment; `created_at` is UTC as ISO 8601, so comments compare as text. `mine`: the user wrote it.
export type ThreadComment = { id: string; author: string; mine: boolean; body: string; url: string; created_at: string };
