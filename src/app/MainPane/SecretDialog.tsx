import { useEffect, useState } from "react";
import { isRemote, poll } from "../../transport";
import { SecretPaste } from "./SecretPaste";
import { SecretSaved } from "./SecretSaved";

// A secret an agent asked for with `harness secret request` (src-tauri/src/secrets.rs). The value goes to the Mac and
// into a file only; it is never shown, and the field is cleared once it is sent.
export type SecretRequest = { id: string; name: string; reason: string; seconds_left: number };
export function SecretDialog() {
  const [requests, setRequests] = useState<SecretRequest[]>([]);
  const [saved, setSaved] = useState(false);
  useEffect(() => {
    const load = () => poll<SecretRequest[]>("secret_requests").then(setRequests, () => {});
    load();
    const timer = setInterval(load, 2000);
    return () => clearInterval(timer);
  }, []);
  const first = requests[0];
  if (saved) return <SecretSaved onClose={() => setSaved(false)} />;
  return first ? (
    <SecretPaste
      key={first.id}
      request={first}
      onDone={(sent) => {
        setRequests((r) => r.filter((x) => x.id !== first.id));
        if (sent && isRemote) setSaved(true);
      }}
    />
  ) : null;
}
