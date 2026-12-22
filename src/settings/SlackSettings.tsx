import { useEffect, useState } from "react";
import { invoke, isRemote } from "../transport";
import { SlackVoiceSection } from "./SlackVoice";
import { SlackReaction } from "./SlackReaction";
import { SignInAgain } from "../slack/SignInAgain";
import { HelpTip } from "../HelpTip";
import { HELP_LINKS } from "../helpLinks";

// The Slack workspace signed in to (slack/store.rs `Workspace`); never a token.
type Workspace = { team_id: string; team: string; url: string; user_id: string; user: string; expires_at: number; scopes?: string[] };
// `needs_resign_in`: signed in with a token that lacks a scope Harness now asks for (posting as the user, images,
// reactions, custom emoji), so it needs a new sign-in. `reaction`: the emoji's name, without colons, that pulls a thread in.
export type SlackStatus = { workspace: Workspace | null; mentions: boolean; needs_resign_in: boolean; reaction: string };

// The Settings tab for Slack: signing in to a workspace in the browser, signing out, the mentions box, the reaction
// emoji, and the guide to the user's voice. Signing in and out, the box and the emoji work on the Mac only; the phone
// shows the state.
export function SlackSettings() {
  const [status, setStatus] = useState<SlackStatus | null>(null);
  const [waiting, setWaiting] = useState(false);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => void invoke<SlackStatus>("slack_status").then(setStatus, (e) => setError(String(e))), []);

  async function run(call: () => Promise<SlackStatus>) {
    setError(null);
    try {
      setStatus(await call());
    } catch (e) {
      setError(String(e));
    }
  }

  async function signIn() {
    setWaiting(true);
    await run(() => invoke<SlackStatus>("slack_sign_in"));
    setWaiting(false);
  }

  const workspace = status?.workspace;
  return (
    <div className="slack-settings">
      <h3>Slack</h3>
      <Account status={status} waiting={waiting} signIn={signIn} signOut={() => run(() => invoke<SlackStatus>("slack_sign_out"))} />
      {status?.needs_resign_in && <SignInAgain waiting={waiting} signIn={signIn} />}
      {workspace && (
        <MentionsBox
          on={status.mentions}
          set={(on) => run(() => invoke("set_slack_mentions", { on }).then(() => ({ ...status, mentions: on })))}
        />
      )}
      {workspace && (
        <SlackReaction
          emoji={status.reaction}
          save={(typed) => run(() => invoke<string>("set_slack_reaction", { emoji: typed }).then((reaction) => ({ ...status, reaction })))}
        />
      )}
      {error && <p className="error">{error}</p>}
      {workspace && <SlackVoiceSection />}
    </div>
  );
}

// Who is signed in, or once the back end says no one is, how to sign in; nothing before it answers.
function Account({ status, waiting, signIn, signOut }: { status: SlackStatus | null; waiting: boolean; signIn: () => void; signOut: () => void }) {
  if (status?.workspace) return <SignedIn workspace={status.workspace} signOut={signOut} />;
  return status && <SignIn waiting={waiting} signIn={signIn} />;
}

// Signed in: the workspace and the user, and on the Mac the Sign out button.
function SignedIn({ workspace, signOut }: { workspace: Workspace; signOut: () => void }) {
  return (
    <div className="settings-row">
      <span>
        Signed in to <strong>{workspace.team}</strong> as {workspace.user}
      </span>
      {!isRemote && (
        <button className="close" onClick={signOut}>
          Sign out
        </button>
      )}
    </div>
  );
}

// Signed out, once the back end says so: what signing in does, and its button; while the browser is open, a Cancel
// button instead. Nothing shows before the back end answers, which can be slow just after Harness starts.
function SignIn({ waiting, signIn }: { waiting: boolean; signIn: () => void }) {
  if (isRemote) return <p className="muted">Not signed in. You can sign in to Slack in Harness on your Mac.</p>;
  return (
    <>
      <p className="muted">
        Connect your workspace so Harness can read and send Slack messages as you.
      </p>
      <div className="settings-row">
        {waiting ? (
          <>
            <span className="muted">Waiting for you to answer on Slack's page in your browser…</span>
            <button className="close" onClick={() => void invoke("slack_cancel_sign_in")}>
              Cancel
            </button>
          </>
        ) : (
          <button className="primary" onClick={signIn}>
            Authorize with Slack
          </button>
        )}
        <HelpTip about="Authorize with Slack">
          Harness opens Slack in your browser, where you allow it for your workspace. The token stays in this Mac's
          Keychain.
        </HelpTip>
      </div>
    </>
  );
}

function MentionsBox({ on, set }: { on: boolean; set: (on: boolean) => void }) {
  return (
    <>
      <div className="settings-row">
        <label>
          <input type="checkbox" aria-describedby="slack-mentions-help" disabled={isRemote} checked={on} onChange={(e) => set(e.target.checked)} />{" "}
          Process new mentions and integrate with Collaborate
        </label>
        <HelpTip about="Process new mentions" id="slack-mentions-help" links={[HELP_LINKS.slackGroups]}>
          When someone mentions you or one of your user groups, or sends you a direct message, Harness opens a Collaborate
          tab for that thread.
        </HelpTip>
      </div>
    </>
  );
}
