import { useState, type RefObject } from "react";
import type { Terminal } from "@xterm/xterm";
import { saveImage, sendableImage } from "../images";

export type ImageNote = { text: string; error?: true };

/**
 * Images from "Add image" or pasted at the Mac: each is saved on the Mac and its path pasted into the terminal,
 * followed by a space and no Enter, so the user goes on typing and sends it. `imageNote` says how that is going.
 */
export function useTerminalImages(term: RefObject<Terminal | null>) {
  const [imageNote, setImageNote] = useState<ImageNote | null>(null);
  async function addImages(files: File[]) {
    for (const [index, file] of files.entries()) {
      const name = file.name || "the pasted image";
      setImageNote({ text: `Uploading ${name}${files.length > 1 ? ` (${index + 1} of ${files.length})` : ""}…` });
      try {
        const path = await saveImage(await sendableImage(file));
        term.current?.paste(path);
        term.current?.input(" ");
        setImageNote({ text: `Added ${name}; send your message to include it.` });
      } catch (e) {
        return setImageNote({ text: `Not added: ${name}: ${String(e)}`, error: true });
      }
    }
  }
  return { imageNote, addImages };
}

/** Hands `onImages` the images pasted in `el`, in place of xterm's own paste; returns what stops it. */
export function interceptPastedImages(el: HTMLElement, onImages: (files: File[]) => void) {
  // Before xterm's own paste handler, which would paste only the clipboard's text.
  const onPaste = (e: ClipboardEvent) => {
    const files = [...(e.clipboardData?.files ?? [])].filter((f) => f.type.startsWith("image/"));
    if (!files.length) return;
    e.preventDefault();
    e.stopPropagation();
    onImages(files);
  };
  el.addEventListener("paste", onPaste, true);
  return () => el.removeEventListener("paste", onPaste, true);
}
