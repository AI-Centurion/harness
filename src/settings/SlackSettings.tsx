import { useEffect, useState } from "react";
import { invoke, isRemote } from "../transport";
import { SettingsCard, SettingsRows } from "./window/SettingsCard";
import { SettingsRow, SwitchRow } from "./window/SettingsRow";
import { StatusPill } from "./window/StatusPill";
import { SlackVoiceCard } from "./SlackVoice";
import { SlackReaction } from "./SlackReaction";
import { type IgnoredSender, SlackIgnoredSenders } from "./SlackIgnoredSenders";
import { HelpTip } from "../HelpTip";
import { HELP_LINKS } from "../helpLinks";

// The Slack workspace signed in to (slack/store.rs `Workspace`); never a token.
type Workspace = { team_id: string; team: string; url: string; user_id: string; user: string; expires_at: number; scopes?: string[] };
// `needs_resign_in`: signed in with a token that lacks a scope Harness now asks for (posting as the user, images,
// reactions, custom emoji), so it needs a new sign-in. `reaction`: the emoji's name, without colons, that pulls a thread in.
// `ignored_senders`: the signed-in workspace's senders whose messages open no tab.
export type SlackStatus = { workspace: Workspace | null; mentions: boolean; needs_resign_in: boolean; reaction: string; ignored_senders: IgnoredSender[] };

// The Settings tab for Slack: signing in to a workspace in the browser, signing out, the mentions switch, the reaction
// emoji, the ignored senders, and the guide to the user's voice. Signing in and out, the switch and the emoji work on the Mac only; the phone
// shows the state. `showSignedIn` gets whether someone is signed in.
export function SlackSettings({ showSignedIn }: { showSignedIn: (signedIn: boolean) => void }) {
  const [status, setStatus] = useState<SlackStatus | null>(null);
  const [waiting, setWaiting] = useState(false);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => void invoke<SlackStatus>("slack_status").then(setStatus, (e) => setError(String(e))), []);

  useEffect(() => void (status && showSignedIn(!!status.workspace)), [status]);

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
    <>
      <SettingsCard
        icon="hash"
        tone="tok-built-in"
        title="Slack"
        help={
          <HelpTip about="Slack">
            Harness reads and sends Slack messages as you. You allow it for your workspace on Slack's page in your browser. The token stays in this
            Mac's Keychain.
          </HelpTip>
        }
        end={status && (workspace ? <StatusPill tone="ok">Signed in</StatusPill> : !waiting && <SignIn signIn={signIn} />)}
      >
        {workspace && <SignedIn workspace={workspace} signOut={() => run(() => invoke<SlackStatus>("slack_sign_out"))} />}
        {status?.needs_resign_in && !waiting && (
          <SettingsRow icon="refresh" name="Sign in again" note="So Harness can show images and your workspace's emoji, and post as you">
            <SignIn signIn={signIn} />
          </SettingsRow>
        )}
        {waiting && (
          <SettingsRow name="Answer on Slack's page in your browser">
            <button className="close" onClick={() => void invoke("slack_cancel_sign_in")}>
              Cancel
            </button>
          </SettingsRow>
        )}
        {error && <p className="error">{error}</p>}
      </SettingsCard>
      {workspace && (
        <SettingsRows>
          <MentionsSwitch
            on={status.mentions}
            set={(on) => run(() => invoke("set_slack_mentions", { on }).then(() => ({ ...status, mentions: on })))}
          />
          <SlackReaction
            emoji={status.reaction}
            save={(typed) => run(() => invoke<string>("set_slack_reaction", { emoji: typed }).then((reaction) => ({ ...status, reaction })))}
          />
        </SettingsRows>
      )}
      {workspace && (
        <>
          <SlackIgnoredSenders senders={status.ignored_senders} run={(call) => run(() => call().then((ignored_senders) => ({ ...status, ignored_senders })))} />
          <SlackVoiceCard />
        </>
      )}
      {isRemote && status && <p className="settings-note">{workspace ? "Change these" : "Sign in to Slack"} in Harness on your Mac.</p>}
    </>
  );
}

// The workspace and the user, and on the Mac the Sign out button.
function SignedIn({ workspace, signOut }: { workspace: Workspace; signOut: () => void }) {
  return (
    <SettingsRow icon="person" name={workspace.team}>
      <span className="muted">{workspace.user}</span>
      {!isRemote && (
        <button className="close" onClick={signOut}>
          Sign out
        </button>
      )}
    </SettingsRow>
  );
}

function SignIn({ signIn }: { signIn: () => void }) {
  if (isRemote) return <StatusPill tone="muted">Signed out</StatusPill>;
  return (
    <button className="close" data-primary onClick={signIn}>
      Sign in with Slack
    </button>
  );
}

function MentionsSwitch({ on, set }: { on: boolean; set: (on: boolean) => void }) {
  return (
    <SwitchRow
      icon="at"
      name="Process new mentions"
      help={
        <HelpTip about="Process new mentions" id="slack-mentions-help" links={[HELP_LINKS.slackGroups]}>
          When someone mentions you or one of your user groups, or a person or app sends you a direct message, Harness opens a Collaborate tab for that
          thread.
        </HelpTip>
      }
      describedBy="slack-mentions-help"
      disabled={isRemote}
      on={on}
      setOn={set}
    />
  );
}
