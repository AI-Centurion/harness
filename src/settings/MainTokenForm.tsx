import { useEffect, useState } from "react";
import { openLink } from "../util";
import { PastedTokenForm } from "./PastedTokenForm";
import { SignInCodeForm } from "./SignInCodeForm";
import { type MainTokenProgress, useMainTokenCreation } from "./useMainTokenCreation";

// Gets the main Claude account's token for tasks on GitHub, on the setup page and in Settings → Remote work: the Mac
// runs `claude setup-token` out of sight and saves the token it prints, while this shows how it goes. A token can
// also be pasted by hand. `cancelLabel` names the button that leaves without a token.
export function MainTokenForm({ cancelLabel, onSaved, onCancel }: { cancelLabel: string; onSaved: () => void; onCancel: () => void }) {
  // A new attempt object starts `claude setup-token` again.
  const [attempt, setAttempt] = useState<object>(() => ({}));
  const { progress, sendCode } = useMainTokenCreation(attempt);
  useEffect(() => void (progress.state === "saved" && onSaved()), [progress.state]);

  return (
    <div className="main-token">
      <MainTokenStatus progress={progress} />
      {progress.state === "waiting" && progress.codeAsked && <SignInCodeForm sendCode={sendCode} />}
      <div className="main-token-actions">
        {progress.state === "waiting" && progress.signInLink && (
          <button className="close" onClick={() => openLink(progress.signInLink!)}>
            Open the sign-in page
          </button>
        )}
        {progress.state === "failed" && (
          <button className="close" data-primary onClick={() => setAttempt({})}>
            Try again
          </button>
        )}
        <button className="close" onClick={onCancel}>
          {cancelLabel}
        </button>
      </div>
      <PastedTokenForm onSaved={onSaved} />
    </div>
  );
}

function MainTokenStatus({ progress }: { progress: MainTokenProgress }) {
  if (progress.state === "saved") return <p role="status">Token saved.</p>;
  if (progress.state === "failed") return <p className="error">{progress.reason}</p>;
  return (
    <p role="status">
      <span className="spinner" aria-hidden="true" /> Approve access in your browser, with the account signed in on this Mac…
      {progress.signInLink && " If no browser opened, open the sign-in page."}
    </p>
  );
}
