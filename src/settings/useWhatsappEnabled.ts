import { useEffect, useState } from "react";
import { invoke } from "../transport";

// Whether WhatsApp is on for this user (src-tauri/src/feature_flags.rs); false until the back end answers, or when it fails.
export function useWhatsappEnabled() {
  const [enabled, setEnabled] = useState(false);
  useEffect(() => void invoke<boolean>("whatsapp_enabled").then((on) => setEnabled(on === true), () => {}), []);
  return enabled;
}
