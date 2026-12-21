// A phone getting notifications (push.rs); its push address and keys stay on the Mac.
export type PushPhone = { id: number; label: string; added_at: string };

// This Mac's link to its room on the relay (src-tauri/src/remote/relay_link.rs). `retryIn` is in seconds.
export type RelayLink = { state: "off" | "connecting" | "connected"; error: string | null; retryIn: number | null };

// The relay on the owner's own Cloudflare account (src-tauri/src/remote/own_relay.rs). `available`: this build can set
// one up; `account`: the account it runs on, while it is used; `error`: why the last update of it failed.
export type OwnRelay = { available: boolean; account: string | null; signingIn: boolean; error: string | null };

// Phone access and sharing as switched on this Mac, the relay link that either keeps open, and the relay's address.
export type RemoteStatus = { on: boolean; sharing: boolean; relay: RelayLink; relayOrigin: string; ownRelay: OwnRelay };

export type RunRemote = (call: Promise<RemoteStatus>) => Promise<void>;

// What a pairing link gives the phone that opens it.
export type PairAccess = "full" | "read";
