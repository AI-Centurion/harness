import { useState } from "react";
import { invoke } from "../transport";
import type { ProjectRepository } from "./RepositoryChoice";

export type ClaudeTokenSecretState = ReturnType<typeof useClaudeTokenSecret>;

// Saving a Claude token as the secret that the GitHub runs of `repository` sign in with: the token of its project's
// account, or one the user pasted. A repository that already has one keeps it until `replace`.
export function useClaudeTokenSecret(repository: ProjectRepository | undefined) {
  const [saving, setSaving] = useState(false);
  const [saved, setSaved] = useState(false);
  // The repository already has a token, so the user is asked whether to replace it.
  const [alreadyThere, setAlreadyThere] = useState(false);
  const [error, setError] = useState<string | null>(null);

  function reset() {
    setSaved(false);
    setAlreadyThere(false);
    setError(null);
  }

  // `pasted` is null for the project's account's token.
  async function save(pasted: string | null, replace = false) {
    if (!repository) return;
    reset();
    setSaving(true);
    try {
      const { project_id: projectId, folder } = repository;
      const result = await invoke<"saved" | "already_there">("set_repository_claude_token", { projectId, folder, token: pasted, replace });
      if (result === "saved") setSaved(true);
      else setAlreadyThere(true);
    } catch (e) {
      setError(String(e));
    }
    setSaving(false);
  }

  return { saving, saved, alreadyThere, error, reset, save };
}
