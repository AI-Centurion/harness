import { useState } from "react";
import { CopyIcon } from "../CopyIcon";

// The backup key as selectable text, with a Copy button.
export function BackupKey({ backupKey }: { backupKey: string }) {
  const [copied, setCopied] = useState(false);
  return (
    <div className="setup-command backup-key">
      <code>{backupKey}</code>
      <button
        type="button"
        aria-label={copied ? "Copied" : "Copy the backup key"}
        title={copied ? "Copied" : "Copy"}
        onClick={() =>
          navigator.clipboard.writeText(backupKey).then(
            () => setCopied(true),
            () => {},
          )
        }
      >
        <CopyIcon done={copied} />
      </button>
    </div>
  );
}
