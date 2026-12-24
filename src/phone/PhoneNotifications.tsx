import { useEffect, useState } from "react";
import { invoke } from "../transport";
import { HelpTip } from "../HelpTip";
import { SwitchRow } from "../settings/window/SettingsRow";
import { type PushState, pushState, turnOnPush } from "./push";

// Why this phone cannot get notifications, and what to do about it.
const OBSTACLES: Partial<Record<PushState, string>> = {
  unsupported: "This browser cannot show notifications from Harness.",
  insecure: "Notifications need an https:// page. Open Harness from a pairing link made under Pair phone on the Mac.",
  "home-screen":
    "To get notifications on an iPhone, first add Harness to the Home Screen: tap Share, then Add to Home Screen, and open it from there.",
  blocked: "Notifications are blocked for this page. Allow them in the phone's settings, then come back here.",
};

// The phone's own notifications (src-tauri/src/push.rs), saved at once. Asking for permission must come from a tap,
// so nothing is asked until the switch is turned on.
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

  return (
    <>
      <SwitchRow
        icon="bell"
        name="Notifications"
        help={
          <HelpTip about="Notifications">
            Get a notification on this phone when an agent working on a project asks a question, and when a pull request is ready to merge.
          </HelpTip>
        }
        disabled={busy || (state !== "on" && state !== "off")}
        on={state === "on"}
        setOn={(on) => (on ? turnOn() : turnOff())}
      />
      <div role="status">{OBSTACLES[state] && <p className="settings-line settings-hint">{OBSTACLES[state]}</p>}</div>
      {error && <p className="error">{error}</p>}
    </>
  );
}
