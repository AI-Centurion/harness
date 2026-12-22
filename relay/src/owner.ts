// The relay runs on the owner's own Cloudflare account (src-tauri/src/remote/own_relay) and serves only their Mac's room,
// named in the OWNER_ROOM variable. Without one it serves nobody.
export const servesRoom = (owner: string | undefined, room: string): boolean => owner === room;
