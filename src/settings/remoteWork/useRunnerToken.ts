import { useEffect, useState } from "react";
import { AUTO, MAIN } from "../../accountNames";
import { invoke } from "../../transport";
import type { Account } from "../../util";

export type RunnerToken = ReturnType<typeof useRunnerToken>;

// The Claude account whose token GitHub runners use, for projects that do not choose their own, and the accounts to
// choose from. Values are null until the back end has answered. DeepSeek accounts have an API key, which runners
// cannot use.
export function useRunnerToken(setError: (e: string | null) => void) {
  const [chosen, setChosen] = useState<string | null>(null);
  const [accounts, setAccounts] = useState<string[] | null>(null);
  const [mainSaved, setMainSaved] = useState<boolean | null>(null);
  useEffect(() => {
    const failed = (e: unknown) => setError(String(e));
    invoke<string>("github_runner_account").then(setChosen, failed);
    invoke<Account[]>("list_claude_accounts").then((all) => setAccounts(all.filter((a) => a.kind === "claude").map((a) => a.name)), failed);
    invoke<boolean>("main_claude_token_saved").then(setMainSaved, failed);
  }, []);

  function choose(account: string) {
    const before = chosen;
    setError(null);
    setChosen(account);
    invoke("set_github_runner_account", { account }).catch((e) => {
      setChosen(before);
      setError(String(e));
    });
  }

  const known = chosen !== null && accounts !== null && mainSaved !== null;
  // An added Claude account always has a token; the main login has one only once it is created.
  const available = !known ? null : chosen === MAIN ? mainSaved : chosen !== AUTO || mainSaved || accounts.length > 0;
  return { chosen, choose, accounts, mainSaved, setMainSaved, available };
}
