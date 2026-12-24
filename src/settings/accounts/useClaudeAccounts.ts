import { useEffect, useState } from "react";
import { invoke } from "../../transport";
import type { Account } from "../../util";
import type { Settings } from "../types";

// Runs a call to the back end that changes the accounts, then loads them again; its error shows on the page. Resolves
// to whether the call worked.
export type RunAccountCall = (call: () => Promise<unknown>) => Promise<boolean>;
export type ClaudeAccounts = ReturnType<typeof useClaudeAccounts>;

// The switch threshold of an account the back end has not listed yet (accounts.rs `DEFAULT_THRESHOLD`).
const DEFAULT_THRESHOLD = 95;

// The saved accounts and the choices about them. Only names and kinds come back from the back end, never a token or
// API key. `automatic` and `trimPrompts` are null until it has answered.
export function useClaudeAccounts(showCount: (count: number) => void) {
  const [accounts, setAccounts] = useState<Account[]>([]);
  const [paused, setPaused] = useState<string[]>([]);
  const [thresholds, setThresholds] = useState<Record<string, number>>({});
  const [automatic, setAutomatic] = useState<boolean | null>(null);
  const [trimPrompts, setTrimPrompts] = useState<boolean | null>(null);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);

  const load = () =>
    Promise.all([
      invoke<Account[]>("list_claude_accounts"),
      invoke<string[]>("list_paused_claude_accounts"),
      invoke<Record<string, number>>("list_claude_account_thresholds"),
    ]).then(
      ([a, p, t]) => {
        setAccounts(a);
        setPaused(p);
        setThresholds(t);
        showCount(a.length + 1);
      },
      (e) => setError(String(e)),
    );
  useEffect(() => {
    void load();
    invoke<Settings>("get_settings").then(
      (s) => {
        setAutomatic(s.automatic);
        setTrimPrompts(s.trim_prompts);
      },
      (e) => setError(String(e)),
    );
  }, []);

  const run: RunAccountCall = async (call) => {
    setBusy(true);
    setError(null);
    let worked = true;
    try {
      await call();
      await load();
    } catch (e) {
      setError(String(e));
      worked = false;
    }
    setBusy(false);
    return worked;
  };

  return {
    accounts,
    paused,
    thresholdOf: (name: string) => thresholds[name] ?? DEFAULT_THRESHOLD,
    busy,
    error,
    run,
    automatic,
    setAutomatic: (on: boolean) => run(() => invoke("set_automatic", { on }).then(() => setAutomatic(on))),
    trimPrompts,
    setTrimPrompts: (on: boolean) => run(() => invoke("set_trim_prompts", { on }).then(() => setTrimPrompts(on))),
  };
}
