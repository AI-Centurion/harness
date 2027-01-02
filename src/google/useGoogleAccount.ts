import { useEffect, useState } from "react";
import { invoke } from "../transport";
import type { GoogleStatus } from "./types";

// The Google account signed in to: `email`, null while signed out and undefined until Harness answers; and signing in,
// which `waiting` says is under way in the browser, stopping that, and signing out.
export function useGoogleAccount() {
  const [email, setEmail] = useState<string | null>();
  const [waiting, setWaiting] = useState(false);
  const [error, setError] = useState<string | null>(null);

  const run = (command: string) => {
    setError(null);
    return invoke<GoogleStatus>(command).then((status) => setEmail(status.email), (e) => setError(String(e)));
  };
  useEffect(() => void run("google_status"), []);

  async function signIn() {
    setWaiting(true);
    await run("google_sign_in");
    setWaiting(false);
  }
  return { email, waiting, error, signIn, cancelSignIn: () => void invoke("google_cancel_sign_in").catch(() => {}), signOut: () => run("google_sign_out") };
}
export type GoogleAccount = ReturnType<typeof useGoogleAccount>;
