import { useState } from "react";
import { invoke } from "../transport";

// Where the token comes from: a saved account, or a token the user pasted.
export type ClaudeTokenSource = { account: string } | { token: string };

export type ClaudeTokenSecretState = ReturnType<typeof useClaudeTokenSecret>;

// Saving a Claude token as the secret that the GitHub runs of the repository in `folder` sign in with. A repository that
// already has one keeps it until `replace`.
export function useClaudeTokenSecret(folder: string) {
  const [saving, setSaving] = useState(false);
  const [saved, setSaved] = useState(false);
  // The source not saved because the repository already has a token, until the user answers.
  const [toReplaceWith, setToReplaceWith] = useState<ClaudeTokenSource | null>(null);
  const [error, setError] = useState<string | null>(null);

  function reset() {
    setSaved(false);
    setToReplaceWith(null);
    setError(null);
  }

  async function save(source: ClaudeTokenSource, replace = false) {
    reset();
    setSaving(true);
    try {
      const result = await invoke<"saved" | "already_there">("set_repository_claude_token", { folder, account: null, token: null, ...source, replace });
      if (result === "saved") setSaved(true);
      else setToReplaceWith(source);
    } catch (e) {
      setError(String(e));
    }
    setSaving(false);
  }

  // Saves without a question when only one account has a token; with several, or none, the user picks or pastes one.
  async function saveFromOnlyAccount() {
    const accounts = await invoke<string[]>("accounts_with_claude_token");
    if (accounts.length === 1) await save({ account: accounts[0] });
  }

  return { saving, saved, toReplaceWith, error, reset, save, saveFromOnlyAccount };
}
