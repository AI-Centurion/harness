// The mock archive: finished tickets and a conversation, as `list_archived_queue` answers them.
import type { ArchivedItem } from "../util";
import { makeItem } from "./fixtures";

const archivedItem = (id: number, text: string, over: Partial<ArchivedItem> = {}): ArchivedItem => ({
  ...makeItem({ id, text, state: "review", project_id: "harness", archived_at: "2026-12-22T10:00:00Z", created_at: "2026-12-21T10:00:00Z", category: "feature", model: "opus", size: "medium" }),
  times: {} as ArchivedItem["times"],
  spawned: {},
  usage: { models: [], input: 0, output: 0, cache_read: 0, cache_write: 0, agent_secs: 0, sessions: 0 },
  times_line: "",
  usage_line: "",
  ...over,
});
const pullRequest = (number: number) => ({ pr_number: number, pr_url: `https://github.com/acme/harness/pull/${number}` });

const ARCHIVE = [
  archivedItem(98, "Show the version in the About dialog", { ...pullRequest(39), size: "small" }),
  archivedItem(97, "The sidebar flickers when a project is renamed", { ...pullRequest(38), category: "bug", issue_url: "https://github.com/acme/harness/issues/31" }),
  archivedItem(94, "Import tickets from Jira", { ...pullRequest(36), jira_url: "https://acme.atlassian.net/browse/HAR-12" }),
  archivedItem(95, "Remove the old import button", { ...pullRequest(37), category: "chore", size: "small", group_id: 94 }),
  archivedItem(93, "How does the overnight section pick its items?", { kind: "conversation", category: null, size: null }),
  archivedItem(91, "Try a horizontal queue", { deleted: true }),
  archivedItem(90, "Keep the terminal's scroll position when switching projects", { ...pullRequest(34), category: "bug", automerge: true, merge_without_user_reason: "automerge" }),
];

// The archived items whose text holds `search`, the discarded ones only with `deleted`.
export const archivedItems = ({ deleted = false, search = null }: { deleted?: boolean; search?: string | null }) =>
  ARCHIVE.filter((i) => (deleted || !i.deleted) && i.text.toLowerCase().includes((search ?? "").toLowerCase()));
