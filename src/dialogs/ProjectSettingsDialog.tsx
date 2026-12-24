import { useEffect, useRef, useState } from "react";
import { SettingsWindow } from "../settings/window/SettingsWindow";
import { invoke } from "../transport";
import { type Account, type PrVisibility, type Project } from "../util";
import { InstructionsPage } from "./projectSettings/InstructionsPage";
import { ProjectAccountsPage } from "./projectSettings/ProjectAccountsPage";
import { PullRequestsPage } from "./projectSettings/PullRequestsPage";
import { useInstructions } from "./projectSettings/useInstructions";

// A project's settings from the back end. `github_runner_account` is the project's own choice for GitHub runners, empty
// when it follows `app_github_runner_account`.
export type ProjectSettings = { instructions: string; github_runner_account: string; app_github_runner_account: string };

// A project's settings. Each change is saved as it is made. `busy`: a change to the project is saving, so its controls
// are disabled until it ends. `onAccount`, `onPrVisibility` and `onDependabotPrs` store a change and show it on
// `project` at once; they reject when it could not be stored, with `project` put back.
export function ProjectSettingsDialog({
  project,
  busy,
  onAccount,
  onPrVisibility,
  onDependabotPrs,
  onClose,
}: {
  project: Project;
  busy: boolean;
  onAccount: (account: string) => Promise<void>;
  onPrVisibility: (visibility: Record<string, PrVisibility>) => Promise<void>;
  onDependabotPrs: (on: boolean, overrides: Record<string, boolean>) => Promise<void>;
  onClose: () => void;
}) {
  const dialog = useRef<HTMLDialogElement>(null);
  const [loaded, setLoaded] = useState<{ settings: ProjectSettings; accounts: Account[] } | null>(null);
  const [error, setError] = useState<string | null>(null);
  const instructions = useInstructions(project.id, loaded?.settings.instructions, setError);
  useEffect(() => {
    Promise.all([invoke<ProjectSettings>("get_project_settings", { id: project.id }), invoke<Account[]>("list_claude_accounts")]).then(
      ([settings, accounts]) => setLoaded({ settings, accounts }),
      (e) => setError(String(e)),
    );
  }, []);

  function store(change: Promise<void>) {
    setError(null);
    change.catch((e) => setError(String(e)));
  }

  // Stores what was typed just before. When that fails the window stays open with the error; closing again leaves it.
  async function close() {
    if (error || (await instructions.saveNow())) dialog.current?.close();
  }

  return (
    <SettingsWindow
      dialog={dialog}
      project={project.name}
      error={error}
      close={() => void close()}
      onClose={onClose}
      pages={[
        { name: "Instructions", icon: "document", content: <InstructionsPage project={project} instructions={instructions} /> },
        {
          name: "Accounts",
          icon: "person",
          content: (
            <ProjectAccountsPage
              project={project}
              accounts={loaded?.accounts ?? null}
              settings={loaded?.settings ?? null}
              busy={busy}
              setAccount={(account) => store(onAccount(account))}
            />
          ),
        },
        {
          name: "Pull requests",
          icon: "pullRequest",
          content: (
            <PullRequestsPage
              project={project}
              busy={busy}
              setPrVisibility={(choices) => store(onPrVisibility(choices))}
              setDependabotPrs={(on, overrides) => store(onDependabotPrs(on, overrides))}
            />
          ),
        },
      ]}
    />
  );
}
