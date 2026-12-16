import { checkConnection, connection, isRemote } from "../transport";

// After a command that restarts the Mac failed: true when this is the phone and the Mac has gone, since its quitting
// can cut off the answer. The "Can't connect" screen covers that.
export async function detectMacGone(trigger: string) {
  if (!isRemote) return false;
  await checkConnection(trigger);
  return !connection.reachable();
}
