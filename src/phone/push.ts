import { invoke } from "../transport";
import { phoneLabel } from "./phoneLabel";

export type PushState = "loading" | "unsupported" | "insecure" | "home-screen" | "blocked" | "off" | "on";

// On iPhone and iPad, Web Push works only in a page added to the Home Screen; there the page runs standalone.
export const ios = /iPhone|iPad/.test(navigator.userAgent) || (/Macintosh/.test(navigator.userAgent) && navigator.maxTouchPoints > 1);
export const standalone = matchMedia("(display-mode: standalone)").matches || (navigator as { standalone?: boolean }).standalone === true;

export async function pushState(): Promise<PushState> {
  return findPushBlocker() ?? (await readSubscriptionState());
}

// What keeps this page from getting notifications, found without asking the browser's push service or the Mac.
function findPushBlocker(): PushState | null {
  if (!isSecureContext) return "insecure";
  if (ios && !standalone) return "home-screen";
  if (!("serviceWorker" in navigator) || !("PushManager" in window) || !("Notification" in window)) return "unsupported";
  if (Notification.permission === "denied") return "blocked";
  return null;
}

// On when this browser holds a subscription the Mac knows, with permission granted.
async function readSubscriptionState(): Promise<PushState> {
  const sub = await (await navigator.serviceWorker.ready).pushManager.getSubscription();
  const status = sub && (await invoke<{ subscribed: boolean }>("push_status", { endpoint: sub.endpoint }));
  return Notification.permission === "granted" && status?.subscribed ? "on" : "off";
}

// Call straight from a tap: Safari refuses a permission request that is not.
export async function turnOnPush() {
  if ((await Notification.requestPermission()) !== "granted") return;
  const { key } = await invoke<{ key: number[] }>("push_status", { endpoint: null });
  const push = (await navigator.serviceWorker.ready).pushManager;
  const sub = (await push.getSubscription()) ?? (await push.subscribe({ userVisibleOnly: true, applicationServerKey: new Uint8Array(key) }));
  const { endpoint, keys } = sub.toJSON();
  // Kept in this browser so the Mac replaces this phone's entry when it subscribes again with a new endpoint.
  let device = localStorage.getItem("pushDevice");
  if (!device) localStorage.setItem("pushDevice", (device = crypto.randomUUID()));
  await invoke("push_subscribe", { endpoint, p256dh: keys?.p256dh, auth: keys?.auth, label: phoneLabel(), device });
}
