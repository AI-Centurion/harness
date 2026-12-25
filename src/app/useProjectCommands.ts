import { useState } from "react";
import { type Project } from "../util";
import { useOptimisticCall } from "./useOptimisticCall";
import { accountChange, patchProject } from "./projectChange";

// Project commands that show their change at once. The busy key is the project id, so each project runs one at a time.
// `projects` is the list as last loaded (`setLoadedProjects`) with the changes of the commands still running; every
// command ends with `reload`, which runs when the command ends and may use loaders made after this hook.
export function useProjectCommands({ reload }: { reload: () => void }) {
  const [loadedProjects, setLoadedProjects] = useState<Project[]>([]);
  // A project command's error, kept apart from the list's load error because the load that follows the command clears that.
  const [projectError, setProjectError] = useState<string | null>(null);
  const [unarchiveError, setUnarchiveError] = useState<{ id: string; message: string } | null>(null);
  const calls = useOptimisticCall(loadedProjects, { onSuccess: () => setProjectError(null), onError: setProjectError, reload });
  // Runs `cmd` on project `id`, showing `change` at once; an error puts the project back and goes to `onError`, else
  // to the sidebar's project error. False if it failed, or a command already runs on the project.
  const projectCall = (id: string, cmd: string, args: Record<string, unknown>, change: Partial<Project>, onError?: (message: string) => void) =>
    calls.run({ cmd, args: { id, ...args }, key: id, expect: patchProject(id, change), onError });
  // A project command for a form that shows its own error: throws the command's error, or says another one is running.
  async function projectCallOrThrow(id: string, cmd: string, args: Record<string, unknown>, change: Partial<Project>) {
    let failed: string | null = null;
    const ran = await projectCall(id, cmd, args, change, (message) => (failed = message));
    if (!ran) throw failed ?? "Another change to this project is still saving.";
  }
  async function unarchive(id: string) {
    if (await projectCall(id, "unarchive_project", {}, { archived: false }, (message) => setUnarchiveError({ id, message }))) setUnarchiveError(null);
  }
  // shortcut: workers already running keep the rules they started with; tell them if a mid-task switch matters.
  const toggleQuality = (p: Project) => void projectCall(p.id, "set_project_production", { production: !p.production }, { production: !p.production });
  const toggleAutomatic = (p: Project) => void projectCall(p.id, "set_project_automatic", { on: !p.automatic }, { automatic: !p.automatic });
  const setAccount = (p: Project, account: string) => projectCallOrThrow(p.id, "set_project_account", { account }, accountChange(account));
  const setPrVisibility = (p: Project, visibility: Project["pr_visibility"]) =>
    projectCallOrThrow(p.id, "set_project_pr_visibility", { visibility }, { pr_visibility: visibility });
  const setDependabotPrs = (p: Project, on: boolean, overrides: Record<string, boolean>) =>
    projectCallOrThrow(p.id, "set_project_dependabot_prs", { on, overrides }, { dependabot_prs: on, dependabot_overrides: overrides });
  return {
    projects: calls.shown,
    setLoadedProjects,
    busyProjects: calls.busy,
    loadStarted: calls.loadStarted,
    loadLanded: calls.loadLanded,
    projectError,
    unarchiveError,
    unarchive,
    toggleQuality,
    toggleAutomatic,
    setAccount,
    setPrVisibility,
    setDependabotPrs,
  };
}
