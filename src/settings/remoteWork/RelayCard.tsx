import { useState } from "react";
import { HelpTip } from "../../HelpTip";
import { HELP_LINKS } from "../../helpLinks";
import { relayText, type RemoteStatus } from "../../phone";
import { invoke } from "../../transport";
import { SettingsCard } from "../window/SettingsCard";
import { SettingsRow } from "../window/SettingsRow";
import { StatusPill } from "../window/StatusPill";

// Sets up the relay on the owner's own Cloudflare account after a sign-in in the browser (src-tauri/src/remote/
// own_relay.rs), and shows how this Mac's link to it is. `status` is null until the Mac has answered.
export function RelayCard({ status, setStatus }: { status: RemoteStatus | null; setStatus: (s: RemoteStatus) => void }) {
  const [waiting, setWaiting] = useState(false);
  const [error, setError] = useState<string | null>(null);

  async function setUp() {
    setError(null);
    setWaiting(true);
    try {
      setStatus(await invoke<RemoteStatus>("set_up_own_relay"));
    } catch (e) {
      setError(String(e));
    }
    setWaiting(false);
  }

  const own = status?.ownRelay;
  const signingIn = waiting || own?.signingIn;
  // An update that failed is tried again without the user, unless Cloudflare wants a new sign-in.
  const updateError = own?.error && (own.signInNeeded ? own.error : `${own.error} Harness keeps trying.`);
  const failure = error ?? updateError;
  return (
    <SettingsCard
      icon="cloud"
      tone="series-2"
      title="Relay setup"
      help={
        own?.account ? (
          <HelpTip about="Relay setup" action={signingIn ? undefined : { label: "Move to another account", run: () => void setUp() }}>
            <p>
              Your phone, the people you invite and GitHub runners reach this Mac through a relay on your own Cloudflare account. Harness reconnects
              and updates it by itself.
            </p>
            <p>Moving it to another account means pairing your phones again and sending new invite links.</p>
          </HelpTip>
        ) : (
          <HelpTip about="Relay setup" links={[HELP_LINKS.cloudflare]}>
            <p>
              Your phone, the people you invite and GitHub runners reach this Mac through a relay. Harness signs in to Cloudflare in your browser and
              puts the relay on your free account, where it serves only this Mac.
            </p>
            <p>No account yet? Sign up on the sign-in page; it needs no card.</p>
          </HelpTip>
        )
      }
      end={
        status &&
        (own?.account ? (
          <RelayPill status={status} />
        ) : (
          !signingIn && (
            <button className="close" data-primary onClick={setUp}>
              Set up relay
            </button>
          )
        ))
      }
    >
      {own?.account && (
        <SettingsRow icon="person" name="Cloudflare">
          <span className="muted">{own.account}</span>
          {own.signInNeeded && !signingIn && (
            <button className="close" data-primary onClick={setUp}>
              Sign in
            </button>
          )}
        </SettingsRow>
      )}
      {signingIn && (
        <SettingsRow name="Finish signing in to Cloudflare in the browser that opened" note="Copying the link to another browser does not work.">
          <button className="close" onClick={() => void invoke("cancel_own_relay_sign_in")}>
            Cancel
          </button>
        </SettingsRow>
      )}
      {!signingIn && failure && <p className="error">{failure}</p>}
    </SettingsCard>
  );
}

function RelayPill({ status }: { status: RemoteStatus }) {
  const { relay, relayOrigin } = status;
  return (
    <span role="status" title={relayOrigin ? relayText(relay, relayOrigin) : undefined}>
      <RelayState status={status} />
    </span>
  );
}

function RelayState({ status: { relay, ownRelay } }: { status: RemoteStatus }) {
  if (ownRelay.signInNeeded) return <StatusPill tone="error">Sign-in expired</StatusPill>;
  if (relay.state === "connected") return <StatusPill tone="ok">Connected</StatusPill>;
  if (relay.state === "off") return <StatusPill tone="muted">Off</StatusPill>;
  return relay.error ? <StatusPill tone="error">Reconnecting</StatusPill> : <StatusPill tone="muted">Connecting</StatusPill>;
}
