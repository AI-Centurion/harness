import { onDesktop } from "./layout";

// On the desktop, type to the selected agent at once.
export function focusMessageBox() {
  if (onDesktop())
    requestAnimationFrame(() => document.querySelector<HTMLTextAreaElement>(".log-send textarea")?.focus());
}
