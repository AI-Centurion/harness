// With `&attachments=<state>` the mock opens Tom Baker's text chat (Google Messages) in Collaborate, with its reply box in
// one of the states of the attach mockup: empty, attached (a photo, a PDF and text), sending (those, sent and never
// answered), sent, not-added (a photo and a video over 100 MiB) or drop (a file dragged over the box). It turns
// messaging on. The app is driven as a user would drive it, through the page, once it has loaded.
import { meterReading, signedLease, siteWalkthrough } from "./attachmentFiles";

export const ATTACHMENT_STATES = ["empty", "attached", "sending", "sent", "not-added", "drop"] as const;
export type AttachmentState = (typeof ATTACHMENT_STATES)[number];
const REPLY_TEXT = "Signed copy attached, and the meter reading from this morning.";

export function attachmentStateFrom(search: string): AttachmentState | null {
  const wanted = new URLSearchParams(search).get("attachments");
  return ATTACHMENT_STATES.find((s) => s === wanted) ?? null;
}

// While sending, the files and the text are never answered, so the reply stays as it is then.
export const attachmentStateAnswers = (state: AttachmentState | null) => (state === "sending" ? { send_inbox_file: () => new Promise(() => {}), send_inbox_message: () => new Promise(() => {}) } : {});

// What `find` gives, once it gives anything.
async function element<T>(find: () => T | null | undefined | false): Promise<T> {
  for (;;) {
    const found = find();
    if (found) return found;
    await new Promise((r) => setTimeout(r, 50));
  }
}

const buttonNamed = (name: string, within: ParentNode = document) => [...within.querySelectorAll("button")].find((b) => b.textContent?.trim() === name || b.getAttribute("aria-label") === name);

const filesOf = (files: File[]) => {
  const transfer = new DataTransfer();
  files.forEach((f) => transfer.items.add(f));
  return transfer;
};

async function attach(reply: Element, files: File[]) {
  const input = reply.querySelector<HTMLInputElement>("input[type=file]")!;
  input.files = filesOf(files).files;
  input.dispatchEvent(new Event("change", { bubbles: true }));
  await element(() => reply.querySelectorAll(".attachment").length === files.length);
  // The photo's preview, drawn once it has loaded.
  await element(() => reply.querySelector(".attachment img"));
}

function type(reply: Element, text: string) {
  const box = reply.querySelector("textarea")!;
  Object.getOwnPropertyDescriptor(HTMLTextAreaElement.prototype, "value")!.set!.call(box, text);
  box.dispatchEvent(new Event("input", { bubbles: true }));
}

// Opens Tom Baker's chat from the Messages list, then puts its reply box in `state`.
export async function showAttachmentState(state: AttachmentState) {
  // On a phone, Collaborate opens from its button first.
  const visible = (b: HTMLElement | null | undefined) => (b?.offsetParent ? b : null);
  const opener = await element(() => visible(buttonNamed("Messages")) ?? visible(document.querySelector<HTMLButtonElement>(".chat-open-button")));
  if (opener.classList.contains("chat-open-button")) opener.click();
  (await element(() => visible(buttonNamed("Messages")))).click();
  (await element(() => [...document.querySelectorAll('[aria-label="Conversations"] button')].find((b) => b.textContent?.includes("Tom Baker")) as HTMLButtonElement | undefined)).click();
  const reply = await element(() => document.querySelector(".inbox-reply"));
  if (state === "drop") {
    reply.dispatchEvent(new DragEvent("dragover", { bubbles: true, cancelable: true, dataTransfer: filesOf([signedLease()]) }));
    return;
  }
  if (state === "empty") return;
  await attach(reply, state === "not-added" ? [meterReading(), siteWalkthrough()] : [meterReading(), signedLease()]);
  if (state === "not-added") return;
  type(reply, REPLY_TEXT);
  if (state === "sending" || state === "sent") (await element(() => buttonNamed("Send", reply) as HTMLButtonElement | undefined)).click();
}
