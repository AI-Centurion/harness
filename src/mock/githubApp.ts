// The mock back end's answers about GitHub runners in Settings: no GitHub App until one is saved or created, which takes
// CREATION_MS unless cancelled; the first repository has a Claude token of its own; every project follows the app's
// account.
import { AUTO } from "../accountNames";
import type { Project } from "../util";

type Args = Record<string, unknown>;

const CREATION_MS = 3000;

export function githubAppAnswers(projects: () => Project[]): Record<string, (a: Args) => unknown> {
  let appId: string | null = null;
  let cancel = () => {};
  const nameOf = (path: string) => `acme/${path.split("/").pop()}`;
  let withOwnToken = (projects()[0]?.project_contexts ?? []).slice(0, 1).map((f) => nameOf(f.path));
  let appAccount = AUTO;
  const projectAccounts = new Map<unknown, unknown>();
  return {
    github_app_id: () => appId,
    save_github_app: (a) => void (appId = a.appId as string),
    remove_github_app: () => void (appId = null),
    project_repositories: () =>
      projects().flatMap((p) =>
        p.project_contexts.map(({ path }) => ({
          project_id: p.id,
          project_name: p.name,
          name: nameOf(path),
          folder: path,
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
    repositories_with_own_claude_token: () => withOwnToken,
    replace_repository_claude_token: (a) => void (withOwnToken = withOwnToken.filter((name) => name !== a.repository)),
    github_runner_account: () => appAccount,
    set_github_runner_account: (a) => void (appAccount = a.account as string),
    get_project_settings: (a) => ({
      instructions: "",
      github_runner_account: projectAccounts.get(a.id) ?? "",
      app_github_runner_account: appAccount,
    }),
    set_project_github_runner_account: (a) => void projectAccounts.set(a.id, a.account),
  };
}
