// The mock back end's answers about the GitHub App in Settings: none set up until one is saved.
type Args = Record<string, unknown>;

export function githubAppAnswers(): Record<string, (a: Args) => unknown> {
  let appId: string | null = null;
  return {
    github_app_id: () => appId,
    save_github_app: (a) => void (appId = a.appId as string),
    remove_github_app: () => void (appId = null),
  };
}
