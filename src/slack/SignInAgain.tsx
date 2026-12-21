import { useEffect, useState } from "react";
import { invoke, isRemote } from "../transport";
import { type SlackStatus } from "../settings/SlackSettings";

// Shown while the Slack token lacks a scope Harness now asks for (chat:write to post, files:read and files:write for
// images, emoji:read for the workspace's own emoji), as a sign-in from before them does, with the button that signs in again; signing in works on the Mac only.
// `place`: an extra class for where it shows.
export function SignInAgain({ waiting, signIn, place = "" }: { waiting: boolean; signIn: () => void; place?: string }) {
  return (
    <div className={`settings-row slack-sign-in-again ${place}`}>
      <span>Sign in to Slack again so Harness can show images and your workspace's emoji, and post as you.</span>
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
      <SignInAgain waiting={waiting} signIn={signIn} place="slack-claude-notice" />
      {error && <p className="error">{error}</p>}
    </>
  );
}
