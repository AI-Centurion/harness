import type { Server } from "../util";

// What a server's row in the list is titled by: the branch it was started from, or the name its agent gave it when no
// branch was recorded.
export const serverLabel = (s: Server) => s.branch ?? s.name;

// A server row's hover text: what a click does, and the server's name when the row is titled by a different branch.
export function serverTitle(s: Server) {
  const action = s.running ? `Open ${s.url}` : "Its process has ended";
  return serverLabel(s) === s.name ? action : `${action} (server ${s.name})`;
}
