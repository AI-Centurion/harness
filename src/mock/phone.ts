// The mock back end's answers about phone access (src/phone/remote.ts) and the owner's devices, reading and changing
// `s`. The relay counts as connected whenever sharing is on.
import type { Device } from "../sharing";
import type { Shared } from "./shared";

type Args = Record<string, unknown>;

export function phoneAnswers(s: Shared): Record<string, (a: Args) => unknown> {
  return {
    remote_access: () => ({ on: s.sharing, sharing: s.sharing, relay: { state: s.sharing ? "connected" : "off", error: null, retryIn: null } }),
    pairing_link: (a) => `https://relay.ai-centurion.io/m/mock-room/#pair=mock-${String(a.access)}.mock-key`,
    list_devices: () => s.devices,
    decide_device: (a) => void s.devices.forEach((d) => d.key === a.key && (d.access = a.access as Device["access"])),
    remove_device: (a) => {
      s.devices = s.devices.filter((d) => d.key !== a.key);
    },
  };
}
