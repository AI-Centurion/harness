import { useState } from "react";
import { invoke } from "../transport";
import type { RemoteStatus } from "../phone";

const MOVING =
  "Moving the relay changes this Mac's address: pair your phones again, and send new invite links.";

// Which relay this Mac's room is on: the shared one, or one Harness deploys to the owner's own Cloudflare account
// after a sign-in in the browser (src-tauri/src/remote/own_relay.rs). Shown on the Mac only.
export function OwnRelaySetting({
  status,
  setStatus,
}: {
  status: RemoteStatus;
  setStatus: (s: RemoteStatus) => void;
}) {
  const [waiting, setWaiting] = useState(false);
  const [error, setError] = useState<string | null>(null);

  async function run(command: string) {
    setError(null);
    setWaiting(true);
    try {
      setStatus(await invoke<RemoteStatus>(command));
    } catch (e) {
      setError(String(e));
    }
    setWaiting(false);
  }

  const own = status.ownRelay;
  const failure = error ?? own.error;
  return (
    <div>
      {own.account ? (
        <OnOwnRelay
          account={own.account}
          waiting={waiting}
          useShared={() => run("use_shared_relay")}
        />
      ) : (
        <OnSharedRelay
          waiting={waiting || own.signingIn}
          setUp={() => run("set_up_own_relay")}
        />
      )}
      {failure && <p className="error">{failure}</p>}
    </div>
  );
}

function OnSharedRelay({
  waiting,
  setUp,
}: {
  waiting: boolean;
  setUp: () => void;
}) {
  if (waiting) {
    return (
      <div className="settings-row">
        <span className="muted">
          Finish signing in to Cloudflare in your browser. Harness then deploys
          your relay.
        </span>
        <button
          className="close"
          onClick={() => void invoke("cancel_own_relay_sign_in")}
        >
          Cancel
        </button>
      </div>
    );
  }
  return (
    <>
      <div className="settings-row">
        <button className="close" onClick={setUp}>
          Run the relay on my free Cloudflare account
        </button>
      </div>
      <p className="muted">
        Harness signs in to Cloudflare in your browser and deploys the relay to
        your free Cloudflare account, where it serves only this Mac. No account
        yet? Sign up for a free one on the sign-in page; it needs no card.{" "}
        {MOVING}
      </p>
    </>
  );
}

function OnOwnRelay({
  account,
  waiting,
  useShared,
}: {
  account: string;
  waiting: boolean;
  useShared: () => void;
}) {
  return (
    <>
      <div className="settings-row">
        <span>
          The relay runs on your Cloudflare account <strong>{account}</strong>.
        </span>
        <button className="close" disabled={waiting} onClick={useShared}>
          Use the shared relay
        </button>
      </div>
      <p className="muted">
        {MOVING} The relay stays in your Cloudflare account until you delete it
        there.
      </p>
    </>
  );
}
