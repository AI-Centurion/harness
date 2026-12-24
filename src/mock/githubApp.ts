// The mock back end's answers about the GitHub App in Settings: none set up until one is saved or created, which takes
// CREATION_MS unless cancelled. The first repository already has a Claude token. Every project uses the first Claude account.
import type { Account, Project } from "../util";

type Args = Record<string, unknown>;

const CREATION_MS = 3000;

export function githubAppAnswers(projects: () => Project[], accounts: Account[]): Record<string, (a: Args) => unknown> {
  let appId: string | null = null;
  let cancel = () => {};
  const withClaudeToken = new Set(projects()[0]?.project_contexts.slice(0, 1).map((f) => f.path));
  return {
    github_app_id: () => appId,
    save_github_app: (a) => void (appId = a.appId as string),
    remove_github_app: () => void (appId = null),
    project_repositories: () =>
      projects().flatMap((p) =>
        p.project_contexts.map(({ path }) => ({
          project_id: p.id,
          project_name: p.name,
          name: `acme/${path.split("/").pop()}`,
          folder: path,
          claude_account: accounts.find((a) => a.kind === "claude")?.name ?? null,
        })),
      ),
    create_github_app: () =>
      new Promise((resolve, reject) => {
        const created = setTimeout(() => resolve((appId = "123456")), CREATION_MS);
        cancel = () => {
          clearTimeout(created);
          reject("GitHub setup was cancelled.");
        };
      }),
    cancel_github_app_creation: () => cancel(),
    set_repository_claude_token: (a) => {
      const folder = a.folder as string;
      if (withClaudeToken.has(folder) && !a.replace) return "already_there";
      withClaudeToken.add(folder);
      return "saved";
    },
  };
}
