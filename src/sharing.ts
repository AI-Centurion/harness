// Sharing Harness through the relay (src-tauri/src/commands/shared/): who this window is, and the owner's devices.
import { createContext, useContext, useEffect, useState } from "react";
import { invoke } from "./transport";

// "read" is one of the owner's own devices; "guest" is a person the owner invited to a chat, who reads only its projects.
export type Access = "none" | "read" | "guest" | "full";

export type Whoami = {
  access: Access;
  // The caller's name: theirs for read access, else the owner's.
  name: string;
  // The caller's device key for read and guest access, else "owner": the author their chat lines carry.
  login: string;
  // The name of the Mac's user, and the Mac's name.
  owner: string;
  mac: string;
};

// One of the owner's browsers, known by the public key it made when it opened a pairing link. `asking` until the owner
// answers, when its pairing link was used already or too old.
export type Device = { key: string; name: string; access: "full" | "read" | "asking" | "refused"; added_at: string };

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

// The owner's devices, checked every 5 seconds while `on`, so a device asking for access shows within seconds.
export function useDevices(on: boolean) {
  const [devices, setDevices] = useState<Device[]>([]);
  const [tick, setTick] = useState(0);
  useEffect(() => {
    if (!on) return;
    const check = () => invoke<Device[]>("list_devices").then(setDevices, () => {});
    check();
    const timer = setInterval(check, 5000);
    return () => clearInterval(timer);
  }, [on, tick]);
  return { devices, reload: () => setTick((t) => t + 1) };
}

// A person invited to a chat: `login` is their browser's public key, `name` what they typed.
export type Invite = { login: string; name: string; added_at: string };

// The people invited to `chat`, checked every 5 seconds so someone who just opened their link shows.
export function useInvites(chat: number) {
  const [invites, setInvites] = useState<Invite[] | null>(null);
  const [tick, setTick] = useState(0);
  useEffect(() => {
    const check = () => invoke<Invite[]>("invites", { chat }).then(setInvites, () => setInvites((i) => i ?? []));
    check();
    const timer = setInterval(check, 5000);
    return () => clearInterval(timer);
  }, [chat, tick]);
  return { invites, reload: () => setTick((t) => t + 1) };
}

// The first device still waiting for an answer, leaving out those the owner closed the prompt for.
export const asking = (devices: Device[], closed: string[]) => devices.find((d) => d.access === "asking" && !closed.includes(d.key)) ?? null;

// The date a device or person was added, as "3 Dec".
export const day = (at: string) => new Date(at).toLocaleDateString(undefined, { day: "numeric", month: "short" });
