// The mock back end's answers about the GitHub App in Settings: none set up until one is saved or created, which takes
// CREATION_MS unless cancelled. The first repository already has a Claude token.
import type { Account, Project } from "../util";

type Args = Record<string, unknown>;

const CREATION_MS = 3000;

export function githubAppAnswers(projects: () => Project[], accounts: Account[]): Record<string, (a: Args) => unknown> {
  let appId: string | null = null;
  let cancel = () => {};
  const folders = () => projects().flatMap((p) => p.project_contexts.map((f) => f.path));
  const withClaudeToken = new Set(folders().slice(0, 1));
  return {
    github_app_id: () => appId,
    save_github_app: (a) => void (appId = a.appId as string),
    remove_github_app: () => void (appId = null),
    project_repositories: () => folders().map((folder) => ({ name: `acme/${folder.split("/").pop()}`, folder })),
    create_github_app: () =>
      new Promise((resolve, reject) => {
        const created = setTimeout(() => resolve((appId = "123456")), CREATION_MS);
        cancel = () => {
          clearTimeout(created);
          reject("GitHub setup was cancelled.");
        };
      }),
    cancel_github_app_creation: () => cancel(),
    accounts_with_claude_token: () => accounts.filter((a) => a.kind === "claude").map((a) => a.name),
    set_repository_claude_token: (a) => {
      const folder = a.folder as string;
      if (withClaudeToken.has(folder) && !a.replace) return "already_there";
      withClaudeToken.add(folder);
      return "saved";
    },
  };
}
