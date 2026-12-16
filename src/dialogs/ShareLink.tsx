import { useState } from "react";
import { copyText } from "../clipboard";
import { CopyIcon } from "../CopyIcon";

// The chat's address with a button that copies it, or why there is none. `url` is undefined until Harness answers.
export function ShareLink({ url }: { url: string | null | undefined }) {
  const [done, setDone] = useState(false);
  if (url === undefined) return null;
  if (!url) return <p className="muted">Phone access is off, so there is no link to share yet.</p>;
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
