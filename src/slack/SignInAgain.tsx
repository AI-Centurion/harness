import { useEffect, useState } from "react";
import { type SlackStatus } from "../settings/SlackSettings";
import { invoke, isRemote } from "../transport";

// One notice over the Slack tab while the sign-in is from before Harness showed images, so it lacks the permission to
// download them: its button runs the usual sign-in in the browser, which asks for it. The phone points to the Mac.
export function SignInAgain() {
  const [needed, setNeeded] = useState(false);
  const [waiting, setWaiting] = useState(false);
  const [error, setError] = useState<string | null>(null);
  useEffect(() => void invoke<SlackStatus>("slack_status").then((s) => setNeeded(s?.needs_sign_in === true), () => {}), []);
  if (!needed) return null;
  async function signIn() {
    setWaiting(true);
    setError(null);
    try {
      setNeeded((await invoke<SlackStatus>("slack_sign_in")).needs_sign_in);
    } catch (e) {
      setError(String(e));
    }
    setWaiting(false);
  }
  return (
    <p className="slack-sign-in" role="status">
      Sign in to Slack again to see the images in messages and send your own.{" "}
      {isRemote ? (
        "Do it on the Mac."
      ) : (
        <button disabled={waiting} onClick={signIn}>
          {waiting ? "Finish signing in in the browser…" : "Sign in to Slack again"}
        </button>
      )}
      {error && <span className="error"> {error}</span>}
    </p>
  );
}
