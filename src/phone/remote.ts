// A phone getting notifications (push.rs); its push address and keys stay on the Mac.
export type PushPhone = { id: number; label: string; added_at: string };

// This Mac's link to its room on the relay (src-tauri/src/remote/relay_link.rs). `retryIn` is in seconds.
export type RelayLink = { state: "off" | "connecting" | "connected"; error: string | null; retryIn: number | null };

// Phone access and sharing as switched on this Mac, and the relay link that either keeps open.
export type RemoteStatus = { on: boolean; sharing: boolean; relay: RelayLink };

export type RunRemote = (call: Promise<RemoteStatus>) => Promise<void>;

// What a pairing link gives the phone that opens it.
export type PairAccess = "full" | "read";
