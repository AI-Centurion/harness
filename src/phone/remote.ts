// A phone getting notifications (push.rs); its push address and keys stay on the Mac.
export type PushPhone = { id: number; label: string; added_at: string };

// This Mac's link to its room on the relay (src-tauri/src/remote/relay_link.rs). `retryIn` is in seconds.
export type RelayLink = { state: "off" | "connecting" | "connected"; error: string | null; retryIn: number | null };

// The relay on the owner's own Cloudflare account (src-tauri/src/remote/own_relay.rs). `account`: the
// account it runs on, once it is set up; `error`: why the last update of it failed; `signInNeeded`: Cloudflare no longer
// accepts the saved sign-in, or it lacks a permission, so only the user can get updates going again.
export type OwnRelay = { account: string | null; signingIn: boolean; error: string | null; signInNeeded: boolean };

// Phone access and sharing as switched on this Mac, the relay link that either keeps open, and the relay's address, null
// until one is set up.
export type RemoteStatus = { on: boolean; sharing: boolean; relay: RelayLink; relayOrigin: string | null; ownRelay: OwnRelay };

export type RunRemote = (call: Promise<RemoteStatus>) => Promise<void>;
