import { useEffect, useState } from "react";
import { poll } from "../transport";
import { type AccountKind } from "../util";

const DEEPSEEK_IMAGES = "This conversation runs on DeepSeek, whose model can't read images.";
// Why the agent in `pane` cannot be sent images: it runs on DeepSeek (asked when the pane changes and each minute, as
// Automatic can move it to another account); null on Claude or with no pane.
export function useImagesBlocked(pane: string | null | undefined) {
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
  return kind === "deepseek" ? DEEPSEEK_IMAGES : null;
}
