import { useEffect, useSyncExternalStore } from "react";
import { isReadOnly, useMe } from "../sharing";
import { invoke } from "../transport";

// The Jira account signed in to (commands/jira.rs `jira_account`); never its token.
export type JiraAccount = { site: string; email: string; name: string };

// Undefined until the back end answers, null when Jira is not connected. Shared, so connecting in Settings shows the
// sidebar's Jira group at once.
let account: JiraAccount | null | undefined;
const listeners = new Set<() => void>();

export function setJiraAccount(next: JiraAccount | null) {
  if (JSON.stringify(next) === JSON.stringify(account)) return;
  account = next;
  listeners.forEach((listener) => listener());
}

const subscribe = (listener: () => void) => {
  listeners.add(listener);
  return () => void listeners.delete(listener);
};

export async function loadJiraAccount() {
  setJiraAccount((await invoke<JiraAccount | null>("jira_account")) ?? null);
}

export const useSavedJiraAccount = () => useSyncExternalStore(subscribe, () => account);

// The connected account while `open`, asked again each minute, as another of the user's devices shows a sign-in made on
// the Mac. Always null for someone who may only read: Jira shows only what its owner's account sees.
export function useJiraAccount(open: boolean) {
  const readOnly = isReadOnly(useMe());
  const saved = useSavedJiraAccount();
  useEffect(() => {
    if (!open || readOnly) return;
    const load = () => void loadJiraAccount().catch(() => {});
    load();
    const timer = setInterval(load, 60_000);
    return () => clearInterval(timer);
  }, [open, readOnly]);
  return readOnly ? null : saved;
}
