import { useEffect, useState } from "react";
import { invoke, isRemote } from "../transport";
import { type SlackStatus } from "../settings/SlackSettings";

// Shown while the Slack token was granted without chat:write (a sign-in from before Send to Slack asked for it), with
// the button that signs in again; signing in works on the Mac only.
export function SignInAgain({ waiting, signIn }: { waiting: boolean; signIn: () => void }) {
  return (
    <div className="settings-row slack-sign-in-again">
      <span>Sign in to Slack again so Send to Slack can post as you.</span>
      {!isRemote && (
        <button className="primary" disabled={waiting} onClick={signIn}>
          {waiting ? "Waiting for Slack…" : "Sign in again"}
        </button>
      )}
    </div>
  );
}

// SignInAgain on its own, reading the sign-in's state: for the Slack Claude view, outside the Settings tab.
export function SignInAgainNotice() {
  const [status, setStatus] = useState<SlackStatus | null>(null);
  const [waiting, setWaiting] = useState(false);
  const [error, setError] = useState<string | null>(null);
  useEffect(() => void invoke<SlackStatus>("slack_status").then(setStatus, () => {}), []);
  if (!status?.needs_resign_in) return null;
  async function signIn() {
    setWaiting(true);
    setError(null);
    await invoke<SlackStatus>("slack_sign_in").then(setStatus, (e) => setError(String(e)));
    setWaiting(false);
  }
  return (
    <>
      <SignInAgain waiting={waiting} signIn={signIn} />
      {error && <p className="error">{error}</p>}
    </>
  );
}
