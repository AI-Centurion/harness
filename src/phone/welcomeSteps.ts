import { type PushState, standalone } from "./push";

export type WelcomeStep = "home" | "notify";

// Installed already and notifications on (or impossible here): nothing to offer.
export const canSkipNotify = (push: PushState) => push === "on" || push === "unsupported";

// Adding to the home screen is a step only in a browser tab; notifications only when there is something to turn on.
export const countWelcomeSteps = (skipNotify: boolean) => (standalone ? 0 : 1) + (skipNotify ? 0 : 1);

export function isWelcomeShown(done: boolean, reachable: boolean, push: PushState) {
  return !done && reachable && isSecureContext && push !== "loading" && !(standalone && canSkipNotify(push));
}
