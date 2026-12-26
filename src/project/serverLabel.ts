import type { Server } from "../util";

// What a server's row in the list is titled by: the branch it was started from, or the name its agent gave it when no
// branch was recorded.
export const serverLabel = (s: Server) => s.branch ?? s.name;

// The hover text of a server's delete button.
export const stopTitle = (s: Server) => (s.run_id ? "Stop this server on its GitHub runner" : "Stop this server and delete its folder");

// A server row's hover text: what a click does, and the server's name when the row is titled by a different branch.
export function serverTitle(s: Server) {
  const action = s.running ? `Open ${s.url}${s.run_id ? ", on a GitHub runner" : ""}` : "Its process has ended";
  return serverLabel(s) === s.name ? action : `${action} (server ${s.name})`;
}
