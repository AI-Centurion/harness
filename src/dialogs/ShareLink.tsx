import { useState } from "react";
import { copyText } from "../clipboard";
import { CopyIcon } from "../CopyIcon";

// A link to send, with a button that copies it.
export function ShareLink({ url }: { url: string }) {
  const [done, setDone] = useState(false);
  return (
    <div className="settings-row">
      <code>{url}</code>
      <button
        type="button"
        className="close"
        aria-label="Copy link"
        title={done ? "Copied" : "Copy link"}
        onClick={async (ev) => {
          if (!(await copyText(url, ev.currentTarget.closest("dialog")!))) return;
          setDone(true);
          setTimeout(() => setDone(false), 1000);
        }}
      >
        <CopyIcon done={done} />
      </button>
    </div>
  );
}
