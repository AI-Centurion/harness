import { isRemote, WELCOME_KEY } from "../transport";

// Chrome on Android offers installing the page through this event, which can fire before the app has drawn; kept
// for the welcome dialog's Install button. Cancelled only while that dialog may still show, so it holds Chrome's own
// install banner back only then.
export type InstallPrompt = Event & { prompt: () => Promise<{ outcome: string }> };
export let installPrompt: InstallPrompt | null = null;
export const installListeners = new Set<() => void>();
if (isRemote)
  addEventListener("beforeinstallprompt", (e) => {
    if (localStorage.getItem(WELCOME_KEY)) return;
    e.preventDefault();
    installPrompt = e as InstallPrompt;
    installListeners.forEach((l) => l());
  });

// Chrome's install prompt can be shown only once, so it is dropped before it is shown.
export async function installFromWelcome(prompt: InstallPrompt, setPrompt: (prompt: null) => void, next: () => void) {
  installPrompt = null;
  setPrompt(null);
  if ((await prompt.prompt()).outcome === "accepted") next();
}
