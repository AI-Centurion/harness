import type { Project } from "../util";

type Handler = (args: any) => unknown;

// What the commands a project row asks for answer when a test says nothing else.
export const defaultProjectAnswers: Record<string, Handler> = {
  git_repo: () => ({ worktrees: [], branches: [] }),
  pull_requests: () => [],
  markdown_files: () => [],
  commented_pull_requests: () => [],
  pr_verdicts: () => [],
  clean_up_merged: () => null,
  get_expanded_work_rows: () => [],
};

export const sampleProject = (id: string, over: Partial<Project> = {}): Project => ({
  id,
  name: "Proj",
  archived: false,
  hidden: false,
  created_at: "",
  updated_at: "",
  session_ids: [],
  project_contexts: [],
  files: [],
  account: null,
  account_kind: "claude",
  automatic: false,
  paused: false,
  below_line: false,
  production: false,
  dependabot_prs: false,
  dependabot_overrides: {},
  pr_visibility: {},
  usage: null,
  queue: 0,
  servers: [],
  ...over,
});
