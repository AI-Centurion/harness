import { useEffect, useState } from "react";

// Puts the focus back, on close, on what had it on opening, when that is still on the page, as the empty project's Add
// folder button is.
export function useRestoreFocus() {
  const [before] = useState(() => document.activeElement as HTMLElement | null);
  useEffect(() => () => void (before?.isConnected && before.focus()), [before]);
}
