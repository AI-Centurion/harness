import { invoke, isRemote } from "../transport";
import type { Server } from "../util";

// Opens a server in the browser of the device this window is on. Resolves to an error message, or null.
export async function openServer(s: Server): Promise<string | null> {
  try {
    await (isRemote ? invoke("open_server", { id: s.id }) : invoke("open_url", { url: s.url }));
    return null;
  } catch (e) {
    return String(e);
  }
}
