import { useState } from "react";
import { type Whoami, asking, useDevices } from "../sharing";
import { NewDeviceDialog } from "./NewDeviceDialog";

// On the owner's own windows, shows NewDeviceDialog while one of their devices waits for an answer. Closing the
// dialog without answering leaves that device waiting, unasked again until the window reloads.
export function DevicePrompt({ me }: { me: Whoami }) {
  const { devices, reload } = useDevices(me.access === "full");
  const [closed, setClosed] = useState<string[]>([]);
  const request = asking(devices, closed);
  if (!request) return null;
  return <NewDeviceDialog key={request.device.id} request={request} devices={devices} me={me} onDone={reload} onClose={() => setClosed((c) => [...c, request.device.id])} />;
}
