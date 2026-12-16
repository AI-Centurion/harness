import { useEffect, useState } from "react";
import { invoke } from "../transport";
import { type PushState, pushState, turnOnPush } from "./push";

// The phone's own notifications (src-tauri/src/push.rs), saved at once. Asking for permission must come from a tap,
// so nothing is asked until Turn on notifications is pressed.
export function PhoneNotifications() {
  const [state, setState] = useState<PushState>("loading");
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);

  const check = async () => setState(await pushState());
  useEffect(() => void check().catch((e) => (setError(String(e)), setState("off"))), []);

  async function run(call: () => Promise<unknown>) {
    setBusy(true);
    setError(null);
    try {
      await call();
      await check();
    } catch (e) {
      setError(String(e));
    }
    setBusy(false);
  }

  const turnOn = () => run(turnOnPush);

  const turnOff = () =>
    run(async () => {
      const sub = await (await navigator.serviceWorker.ready).pushManager.getSubscription();
      if (!sub) return;
      await invoke("push_unsubscribe", { endpoint: sub.endpoint });
      await sub.unsubscribe();
    });

  const text: Record<PushState, string> = {
    loading: "",
    unsupported: "This browser cannot show notifications from Harness.",
    insecure: "Notifications need Harness's https:// address, shown under Pair phone on the Mac. Open that address instead.",
    "home-screen":
      "To get notifications on an iPhone, first add Harness to the Home Screen: tap Share, then Add to Home Screen, and open it from there.",
    blocked: "Notifications are blocked for this page. Allow them in the phone's settings, then come back here.",
    off: "Get a notification on this phone when an agent working on a project asks a question, and when a pull request is ready to merge.",
    on: "Notifications are on for this phone.",
  };
  return (
    <div className="accounts">
      <h3>Notifications</h3>
      <p className="muted" role="status">
        {text[state]}
      </p>
      {state === "off" && (
        <button className="close" disabled={busy} onClick={turnOn}>
          Turn on notifications
        </button>
      )}
      {state === "on" && (
        <button className="close" disabled={busy} onClick={turnOff}>
          Turn off
        </button>
      )}
      {error && <p className="error">{error}</p>}
    </div>
  );
}
