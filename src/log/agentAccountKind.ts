import { useEffect, useState } from "react";
import { poll } from "../transport";
import { type AccountKind } from "../util";

const DEEPSEEK_IMAGES = "This conversation runs on DeepSeek, whose model can't read images.";

// The kind of account the agent in `pane` runs on (asked when the pane changes and each minute, as Automatic can move
// it to another account); Claude with no pane.
export function useAgentAccountKind(pane: string | null | undefined) {
  const [kind, setKind] = useState<AccountKind>("claude");
  useEffect(() => {
    setKind("claude");
    if (!pane) return;
    let live = true;
    const check = () => poll<AccountKind>("agent_account_kind", { pane }).then((k) => live && setKind(k), () => {});
    check();
    const timer = setInterval(check, 60_000);
    return () => {
      live = false;
      clearInterval(timer);
    };
  }, [pane]);
  return kind;
}

// Why an agent on an account of `kind` cannot be sent images: its model on DeepSeek can't read them; null on Claude.
export const imagesBlockedReason = (kind: AccountKind) => (kind === "deepseek" ? DEEPSEEK_IMAGES : null);
