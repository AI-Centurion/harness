import { useEffect, useState } from "react";
import { invoke } from "../transport";
import { MainTokenForm } from "./MainTokenForm";

// The last step of the first-start setup: a token for the main Claude account. Passed over when the Keychain holds one.
export function MainTokenStep({ onDone }: { onDone: () => void }) {
  const [needed, setNeeded] = useState(false);
  useEffect(() => {
    invoke<boolean>("main_claude_token_saved").then(
      (saved) => (saved ? onDone() : setNeeded(true)),
      () => setNeeded(true),
    );
  }, []);
  if (!needed) return null;
  return (
    <div className="setup setup-session">
      <div className="setup-head">
        <h2>Create a token for GitHub</h2>
        <p>
          Tasks that run on GitHub sign in to Claude with a token, which Harness keeps in this Mac's Keychain. Sessions on this Mac do not use
          it. You can skip this and create it later in Settings → Remote work.
        </p>
      </div>
      <MainTokenForm cancelLabel="Skip" onSaved={onDone} onCancel={onDone} />
    </div>
  );
}
