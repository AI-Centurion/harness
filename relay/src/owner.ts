// A relay deployed to the owner's own Cloudflare account (src-tauri/src/remote/own_relay) serves only the owner's
// Mac's room, named in the OWNER_ROOM variable. The shared relay has no OWNER_ROOM and serves every room.
export const servesRoom = (owner: string | undefined, room: string): boolean => !owner || owner === room;
