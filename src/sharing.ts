// Sharing Harness with people on the tailnet (src-tauri/src/commands/shared.rs): who this window is, the people the
// owner can invite, and the owner's devices.
import { createContext, useContext, useEffect, useState } from "react";
import { invoke } from "./transport";

// "read" is one of the owner's own devices; "guest" is a person the owner invited to a chat, who reads only its projects.
export type Access = "none" | "read" | "guest" | "full";

export type Whoami = {
  access: Access;
  // The caller's name: theirs for read access, else the owner's.
  name: string;
  // The caller's Tailscale login for read access, else "owner": the author their chat lines carry.
  login: string;
  // The owner's name and this Mac's name on the tailnet; empty while phone access is off.
  owner: string;
  mac: string;
};

export type Person = {
  login: string;
  name: string;
  // The device they used last.
  device: string;
  online: boolean;
  last_seen: string | null;
  invited: boolean;
};

export type Device = { id: string; login: string; name: string; os: string };
export type Paired = { device: Device; paired_at: string };
// `asking` until the owner answers `read` or `refused`.
export type DeviceRequest = { device: Device; ip: string; access: "asking" | "read" | "refused"; asked_at: string };
export type Devices = { paired: Paired[]; requests: DeviceRequest[] };

// Full until the back end says otherwise, so the owner's window never flashes read-only.
export const OWNER: Whoami = { access: "full", name: "", login: "owner", owner: "", mac: "" };

// Who this window is, asked once.
export function useWhoami() {
  const [me, setMe] = useState<Whoami>(OWNER);
  useEffect(() => void invoke<Whoami>("whoami").then(setMe, () => {}), []);
  return me;
}

export const isReadOnly = (me: Whoami) => me.access !== "full";

// Who this window is, for the views deep in the tree that change with it (the message box, the chat).
export const MeContext = createContext<Whoami>(OWNER);
export const useMe = () => useContext(MeContext);

// The owner's devices, checked every 5 seconds while `on`, so a device asking to read shows within seconds.
export function useDevices(on: boolean) {
  const [devices, setDevices] = useState<Devices>({ paired: [], requests: [] });
  const [tick, setTick] = useState(0);
  useEffect(() => {
    if (!on) return;
    const check = () => invoke<Devices>("device_requests").then(setDevices, () => {});
    check();
    const timer = setInterval(check, 5000);
    return () => clearInterval(timer);
  }, [on, tick]);
  return { devices, reload: () => setTick((t) => t + 1) };
}

// The first device still waiting for an answer, leaving out those the owner closed the prompt for.
export const asking = (devices: Devices, closed: string[]) =>
  devices.requests.find((r) => r.access === "asking" && !closed.includes(r.device.id)) ?? null;

// When someone offline was last seen, as "last seen 3 days ago"; null when they are online or Tailscale does not say.
export function lastSeen(p: Person, now = Date.now()) {
  if (p.online || !p.last_seen) return null;
  const days = Math.floor((now - Date.parse(p.last_seen)) / 86_400_000);
  if (days < 1) return "last seen today";
  return days === 1 ? "last seen yesterday" : `last seen ${days} days ago`;
}

// The people whose name, login or device has `query` in it, ignoring case.
export function matching<P extends Person>(people: P[], query: string) {
  const q = query.trim().toLowerCase();
  return q ? people.filter((p) => [p.name, p.login, p.device].some((s) => s.toLowerCase().includes(q))) : people;
}
