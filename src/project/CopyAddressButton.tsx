import { useState } from "react";
import { invoke } from "../transport";
import { copyText } from "../clipboard";
import { CopyIcon } from "../CopyIcon";

// Copies a repository's origin URL, or its folder path when it has no origin; the icon turns to a tick for a second.
export function CopyAddressButton({ path }: { path: string }) {
  const [done, setDone] = useState(false);
  const label = done ? "Copied" : "Copy repo address";
  return (
    <button
      className="copy-address"
      aria-label={label}
      title={label}
      onClick={async (ev) => {
        const inside = ev.currentTarget.parentElement!;
        const url = await invoke<string | null>("origin_url", { cwd: path }).catch(() => null);
        if (!(await copyText(url || path, inside))) return;
        setDone(true);
        setTimeout(() => setDone(false), 1000);
      }}
    >
      <CopyIcon done={done} />
    </button>
  );
}
