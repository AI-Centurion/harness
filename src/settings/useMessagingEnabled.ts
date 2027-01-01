import { useEffect, useState } from "react";
import { invoke } from "../transport";

// Whether messaging is on for this user (src-tauri/src/feature_flags.rs); false until the back end answers, or when it fails.
export function useMessagingEnabled() {
  const [enabled, setEnabled] = useState(false);
  useEffect(() => void invoke<boolean>("messaging_enabled").then((on) => setEnabled(on === true), () => {}), []);
  return enabled;
}
