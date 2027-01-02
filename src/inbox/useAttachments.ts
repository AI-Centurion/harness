import { useState } from "react";
import { invoke } from "../transport";
import { largestOutgoingFile, removeOutgoingFile, saveOutgoingFile } from "./outgoingFiles";

export const TOO_LARGE = "Not added: too large to send in a text chat";

// A photo or file attached to a reply in a text chat.
export type Attachment = {
  id: number;
  name: string;
  size: number;
  // An object URL of a photo the browser can draw; null for any other file.
  preview: string | null;
  // Resolves to the file's id on the Mac once it is saved there; null for one that is not sent.
  saved: Promise<string> | null;
  // Why it is not sent, in red on its tile.
  problem: string | null;
  // Stops saving it, once it is removed.
  stopSaving: () => void;
};

// What was attached in each conversation and not sent, kept while the window is open, as useReply keeps the text.
const unsent = new Map<number, Attachment[]>();
let attachmentIds = 0;

const nameOf = (file: File) => file.name || `Pasted photo.${file.type.split("/")[1] || "png"}`;

// An object URL of `file` once it is known to draw, or null for a file that is no photo or cannot be drawn.
async function previewOf(file: File) {
  if (!file.type.startsWith("image/")) return null;
  let url: string | null = null;
  try {
    url = URL.createObjectURL(file);
    const image = new Image();
    image.src = url;
    await image.decode();
    return url;
  } catch {
    if (url) URL.revokeObjectURL(url);
    return null;
  }
}

// The photos and files attached to the reply in `conversation`: each is saved on the Mac as soon as it is added, and
// `send` sends one as a message of its own, then takes it out of the reply.
export function useAttachments(conversation: number) {
  const [attachments, setAttachments] = useState(unsent.get(conversation) ?? []);
  const update = (change: (list: Attachment[]) => Attachment[]) => {
    const next = change(unsent.get(conversation) ?? []);
    unsent.set(conversation, next);
    setAttachments(next);
  };
  const isAttached = (id: number) => (unsent.get(conversation) ?? []).some((a) => a.id === id);
  const patch = (id: number, change: Partial<Attachment>) => update((list) => list.map((a) => (a.id === id ? { ...a, ...change } : a)));
  const drop = (id: number) =>
    update((list) => {
      const preview = list.find((a) => a.id === id)?.preview;
      if (preview) URL.revokeObjectURL(preview);
      return list.filter((a) => a.id !== id);
    });

  async function add(files: File[]) {
    // The Mac checks the size too, so a file is not refused here when it cannot say.
    const largest = await largestOutgoingFile().catch(() => Infinity);
    for (const file of files) {
      const id = ++attachmentIds;
      const name = nameOf(file);
      let removed = false;
      const saved = file.size > largest ? null : saveOutgoingFile(file, name, () => removed);
      const stopSaving = () => void (removed = true);
      update((list) => [...list, { id, name, size: file.size, preview: null, saved, problem: saved ? null : TOO_LARGE, stopSaving }]);
      saved?.catch((e) => patch(id, { saved: null, problem: String(e) }));
      void previewOf(file).then((url) => url && (isAttached(id) ? patch(id, { preview: url }) : URL.revokeObjectURL(url)));
    }
  }

  function remove(attachment: Attachment) {
    attachment.stopSaving();
    attachment.saved?.then(removeOutgoingFile, () => {});
    drop(attachment.id);
  }

  async function send(attachment: Attachment) {
    const file = await attachment.saved!;
    await invoke("send_inbox_file", { conversation, file });
    drop(attachment.id);
  }

  return { attachments, sendable: attachments.filter((a) => a.saved), add, remove, send };
}
export type Attachments = ReturnType<typeof useAttachments>;
