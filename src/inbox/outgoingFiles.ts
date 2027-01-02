import { invoke } from "../transport";

// How a photo or file attached to a text chat's reply gets onto the Mac (inbox/outgoing_files.rs): a web page's picker
// gives bytes, not a path, so they go over in parts of this size, as ordinary commands the phone page carries too.
const PART_SIZE = 1024 * 1024;

let largest: Promise<number> | null = null;

// The largest file a text chat sends, in bytes, as the Mac says; asked once.
export function largestOutgoingFile() {
  largest ??= invoke<number>("largest_outgoing_file").catch((e) => {
    largest = null;
    throw e;
  });
  return largest;
}

function toBase64(bytes: Uint8Array) {
  let text = "";
  for (let i = 0; i < bytes.length; i += 0x8000) text += String.fromCharCode(...bytes.subarray(i, i + 0x8000));
  return btoa(text);
}

// Saves `file` on the Mac, to be sent as `name`; its id there, for send_inbox_file. Stops between parts once
// `isRemoved` says the user took it out of the reply.
export async function saveOutgoingFile(file: File, name: string, isRemoved: () => boolean): Promise<string> {
  const id = await invoke<string>("new_outgoing_file", { name, size: file.size });
  for (let offset = 0; offset < file.size && !isRemoved(); offset += PART_SIZE) {
    const part = new Uint8Array(await file.slice(offset, offset + PART_SIZE).arrayBuffer());
    await invoke("add_outgoing_file_part", { file: id, offset, part: toBase64(part) });
  }
  return id;
}

export const removeOutgoingFile = (id: string) => void invoke("remove_outgoing_file", { file: id }).catch(() => {});
