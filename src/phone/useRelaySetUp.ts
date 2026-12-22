import { useEffect, useState } from "react";
import { invoke, isRemote } from "../transport";
import { type RemoteStatus } from "./remote";

// Whether this Mac has a relay for phones to connect through: false until the Mac says so, asked every 5 seconds until
// then. Never asked on the phone, which pairs no other phone.
export function useRelaySetUp() {
  const [setUp, setSetUp] = useState(false);
  useEffect(() => {
    if (isRemote || setUp) return;
    const check = () => invoke<RemoteStatus>("remote_access").then((s) => setSetUp(!!s.relayOrigin)).catch(() => {});
    void check();
    const timer = setInterval(check, 5000);
    return () => clearInterval(timer);
  }, [setUp]);
  return setUp;
}
