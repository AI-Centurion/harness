import { useState } from "react";
import { invoke } from "../transport";
import type { RemoteStatus } from "./remote";
import { HelpTip } from "../HelpTip";
import { HELP_LINKS } from "../helpLinks";

// Sets up the relay phones and invited people reach this Mac through: Harness deploys it to the owner's own Cloudflare
// account after a sign-in in the browser (src-tauri/src/remote/own_relay.rs). Shown on the Mac only.
export function OwnRelaySetting({
  status,
  setStatus,
}: {
  status: RemoteStatus;
  setStatus: (s: RemoteStatus) => void;
}) {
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

  const own = status.ownRelay;
  const failure = error ?? own.error;
  return (
    <div>
      {waiting || own.signingIn ? <SigningIn /> : own.account ? <OnAccount account={own.account} setUp={setUp} /> : <NotSetUp setUp={setUp} />}
      {failure && <p className="error">{failure}</p>}
    </div>
  );
}

function SigningIn() {
  return (
    <div className="settings-row">
      <span className="muted">
        Finish signing in to Cloudflare in the browser that opened; it does not work if you copy the link to another browser. Harness then
        deploys your relay.
      </span>
      <button className="close" onClick={() => void invoke("cancel_own_relay_sign_in")}>
        Cancel
      </button>
    </div>
  );
}

function NotSetUp({ setUp }: { setUp: () => void }) {
  return (
    <>
      <p className="muted">Phones and the people you invite reach this Mac through a relay.</p>
      <div className="settings-row">
        <button className="close" onClick={setUp}>
          Run the relay on my free Cloudflare account
        </button>
        <HelpTip about="Run the relay" links={[HELP_LINKS.cloudflare]}>
          <p>
            Harness signs in to Cloudflare in your browser and deploys the relay to your free Cloudflare account, where it serves only this
            Mac. No account yet? Sign up for a free one on the sign-in page; it needs no card.
          </p>
          <p>Phones you paired and invite links you sent before this stop working: pair and invite again.</p>
        </HelpTip>
      </div>
    </>
  );
}

function OnAccount({ account, setUp }: { account: string; setUp: () => void }) {
  return (
    <div className="settings-row">
      <span>
        The relay runs on your Cloudflare account <strong>{account}</strong>.
      </span>
      <button className="close" onClick={setUp}>
        Sign in again
      </button>
      <HelpTip about="Sign in to Cloudflare again">
        Sign in again if Harness cannot update the relay, or to move it to another Cloudflare account. Another account changes this Mac's
        address: pair your phones again, and send new invite links.
      </HelpTip>
    </div>
  );
}
