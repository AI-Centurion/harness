// A phone getting notifications (push.rs); its push address and keys stay on the Mac.
export type PushPhone = { id: number; label: string; added_at: string };

export type RemoteStatus = {
  on: boolean;
  url: string | null;
  https_url: string | null;
  https_error: string | null;
  token: string;
  error: string | null;
};

export type RunRemote = (call: Promise<RemoteStatus>) => Promise<void>;

// The address over HTTPS when the Mac has one.
export const readPairingUrl = (status: RemoteStatus | null) => status?.https_url ?? status?.url;
