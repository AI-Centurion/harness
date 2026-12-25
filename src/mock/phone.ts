// The mock back end's answers about phone access (src/phone/remote.ts) and the owner's devices, reading and changing
// `s`. Once set up, the relay counts as connected whenever sharing is on. Each paired phone has relayed a fixed share of the quota.
import type { PushPhone } from "../phone/remote";
import type { Device } from "../sharing";
import type { Shared } from "./shared";

type Args = Record<string, unknown>;

const GIB = 1024 ** 3;
const DAY_MS = 24 * 60 * 60 * 1000;
export const RELAY = "https://harness-relay.harness-1a2b3c4d.workers.dev";
const RELAYED = [0.62, 0.08];

// Each paired phone's bytes today against the relay's daily quota, resetting at the next midnight UTC.
export function phoneUsage(s: Shared, now = Date.now()) {
  const resetsAt = (Math.floor(now / DAY_MS) + 1) * (DAY_MS / 1000);
  return s.devices
    .filter((d) => d.access === "full" || d.access === "read")
    .map((d, i) => ({ name: d.name, bytes: Math.round((RELAYED[i] ?? 0) * GIB), quota: GIB, resetsAt }));
}

export function phoneAnswers(s: Shared): Record<string, (a: Args) => unknown> {
  let pushPhones: PushPhone[] = [{ id: 1, label: "iPhone (Safari)", added_at: "2026-03-02T09:00:00Z" }];
  let phoneAccess = true;
  const remoteAccess = () => ({
    on: s.sharing && phoneAccess,
    sharing: s.sharing,
    relay: { state: s.sharing && s.relaySetUp ? "connected" : "off", error: null, retryIn: null },
    relayOrigin: s.relaySetUp ? RELAY : null,
    ownRelay: { account: s.relaySetUp ? "Will's Account" : null, signingIn: false, error: null, signInNeeded: false },
  });
  return {
    remote_access: remoteAccess,
    set_remote_access: (a) => ((phoneAccess = a.on as boolean), remoteAccess()),
    set_up_own_relay: () => ((s.relaySetUp = true), remoteAccess()),
    cancel_own_relay_sign_in: () => undefined,
    pairing_link: (a) => `${RELAY}/m/mock-room/#pair=mock-${String(a.access)}.mock-key`,
    list_devices: () => s.devices,
    phone_usage: () => phoneUsage(s),
    decide_device: (a) => void s.devices.forEach((d) => d.key === a.key && (d.access = a.access as Device["access"])),
    remove_device: (a) => {
      s.devices = s.devices.filter((d) => d.key !== a.key);
    },
    push_phones: () => pushPhones,
    remove_push_phone: (a) => {
      pushPhones = pushPhones.filter((p) => p.id !== a.id);
    },
  };
}
