// Photos and files attached to a reply in a Google Messages chat: the paperclip, the tiles, paste and drop, and the
// order they are sent in.
import { act, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { invoke } from "@tauri-apps/api/core";
import { expect, test, vi } from "vitest";
import { backend, button, calls } from "../chat/chat.helpers";
import { inboxAnswers } from "../mock/inbox";
import { ReplyBox } from "./ReplyBox";

const LARGEST = inboxAnswers.largest_outgoing_file();
const lease = () => new File(["%PDF-1.7"], "Signed lease.pdf", { type: "application/pdf" });
const notes = () => new File(["notes"], "Notes.txt", { type: "text/plain" });
const plan = () => new File(["plan"], "Plan.docx");
// A file that says it is over the limit, without taking the memory.
const video = () => {
  const file = new File([""], "Site walkthrough.mov", { type: "video/quicktime" });
  Object.defineProperty(file, "size", { value: LARGEST + 1 });
  return file;
};

// The mock's answers, with each saved file given an id from its name, and `over` in place of any.
function macWith(over: Record<string, (a: any) => unknown> = {}) {
  backend({ ...inboxAnswers, new_outgoing_file: (a: { name: string }) => `id-${a.name}`, ...over });
}

// Sends, in the order they went: each file's id, and each text.
const sends = () => vi.mocked(invoke).mock.calls.filter(([c]) => c === "send_inbox_file" || c === "send_inbox_message").map(([, a]) => (a as { file?: string; text?: string }).file ?? (a as { text: string }).text);

const replyBox = (conversation: number, service = "google_messages", onSent = vi.fn()) => render(<ReplyBox conversation={conversation} service={service} onSent={onSent} />);
const reply = () => screen.getByRole("textbox", { name: "Reply" }) as HTMLTextAreaElement;
const fileInput = () => document.querySelector<HTMLInputElement>("input[type=file]")!;
const attach = (...files: File[]) => act(async () => void fireEvent.change(fileInput(), { target: { files } }));
const tiles = () => [...document.querySelectorAll(".attachment")].map((t) => t.querySelector(".attachment-name")!.textContent);
const press = (name: string) => act(async () => void fireEvent.click(button(name)));

test("only a Google Messages chat has the paperclip; WhatsApp and Instagram chats still send text", async () => {
  macWith();
  replyBox(101);
  expect(button("Attach a photo or file").title).toBe("Attach a photo or file");
  expect(fileInput().multiple && !fileInput().accept).toBe(true);
  for (const [conversation, service] of [[102, "whatsapp"], [103, "instagram"]] as const) {
    document.body.innerHTML = "";
    replyBox(conversation, service);
    expect(screen.queryByRole("button", { name: "Attach a photo or file" })).toBeNull();
    fireEvent.change(reply(), { target: { value: "Hi" } });
    await press("Send");
  }
  expect(calls("send_inbox_message")).toEqual([{ conversation: 102, text: "Hi" }, { conversation: 103, text: "Hi" }]);
});

test("each attached file is a tile with its name and size, saved on the Mac in parts; Remove deletes it", async () => {
  macWith();
  replyBox(104);
  await attach(lease(), notes());
  expect(tiles()).toEqual(["Signed lease.pdf", "Notes.txt"]);
  expect(screen.getAllByText("1 KB")).toHaveLength(2);
  // A file that is no photo, or a photo that cannot be drawn, shows the document icon.
  expect(screen.getAllByRole("img", { name: "File" })).toHaveLength(2);
  expect(calls("new_outgoing_file")).toEqual([{ name: "Signed lease.pdf", size: 8 }, { name: "Notes.txt", size: 5 }]);
  await waitFor(() => expect(calls("add_outgoing_file_part")).toContainEqual({ file: "id-Notes.txt", offset: 0, part: btoa("notes") }));
  await press("Remove Signed lease.pdf");
  expect(tiles()).toEqual(["Notes.txt"]);
  await waitFor(() => expect(calls("remove_outgoing_file")).toEqual([{ file: "id-Signed lease.pdf" }]));
});

test("attachments stay with the conversation's unsent reply when its view closes and opens again", async () => {
  macWith();
  const first = replyBox(105);
  await attach(lease());
  first.unmount();
  replyBox(105);
  expect(tiles()).toEqual(["Signed lease.pdf"]);
});

test("Send sends each file as a message of its own, one at a time, then the text, and empties the reply", async () => {
  const onSent = vi.fn();
  macWith();
  replyBox(106, "google_messages", onSent);
  await attach(lease(), notes());
  fireEvent.change(reply(), { target: { value: "Signed copy attached" } });
  await press("Send");
  expect(sends()).toEqual(["id-Signed lease.pdf", "id-Notes.txt", "Signed copy attached"]);
  expect(calls("send_inbox_file")[0]).toEqual({ conversation: 106, file: "id-Signed lease.pdf" });
  expect([tiles(), reply().value]).toEqual([[], ""]);
  expect(onSent).toHaveBeenCalledOnce();
});

test("files send with no text", async () => {
  macWith();
  replyBox(107);
  expect(button("Send").disabled).toBe(true);
  await attach(lease());
  expect(button("Send").disabled).toBe(false);
  await press("Send");
  expect(sends()).toEqual(["id-Signed lease.pdf"]);
});

test("when the second of three files fails, the first leaves the reply, the rest and the text stay, and trying again does not send the first twice", async () => {
  let refuse = true;
  macWith({ send_inbox_file: (a: { file: string }) => (refuse && a.file === "id-Notes.txt" ? Promise.reject("Google Messages did not answer.") : null) });
  replyBox(108);
  await attach(lease(), notes(), plan());
  fireEvent.change(reply(), { target: { value: "All three" } });
  await press("Send");
  expect(sends()).toEqual(["id-Signed lease.pdf", "id-Notes.txt"]);
  expect(screen.getByText("Google Messages did not answer.")).toBeTruthy();
  expect([tiles(), reply().value]).toEqual([["Notes.txt", "Plan.docx"], "All three"]);
  refuse = false;
  await press("Send");
  expect(sends()).toEqual(["id-Signed lease.pdf", "id-Notes.txt", "id-Notes.txt", "id-Plan.docx", "All three"]);
  expect(screen.queryByText("Google Messages did not answer.")).toBeNull();
});

test("a file over the limit says it was not added and is left out; Send stays off when it is all there is", async () => {
  macWith();
  replyBox(109);
  await attach(video());
  expect(screen.getByText("Not added: too large to send in a text chat")).toBeTruthy();
  expect(calls("new_outgoing_file")).toEqual([]);
  expect(button("Send").disabled).toBe(true);
  await attach(lease());
  await press("Send");
  expect(sends()).toEqual(["id-Signed lease.pdf"]);
  expect(tiles()).toEqual(["Site walkthrough.mov"]);
});

test("a file the Mac could not save says why, and is not sent", async () => {
  macWith({ new_outgoing_file: () => Promise.reject("Could not save the attachment on the Mac: disk full") });
  replyBox(110);
  await attach(lease());
  expect(await screen.findByText("Could not save the attachment on the Mac: disk full")).toBeTruthy();
  expect(button("Send").disabled).toBe(true);
});

test("while sending, the tiles say so and the paperclip, Remove and Send are off; Enter does not send again", async () => {
  let answer = () => {};
  macWith({ send_inbox_file: () => new Promise<void>((r) => (answer = r)) });
  replyBox(111);
  await attach(lease());
  await press("Send");
  expect(screen.getAllByText("Sending…")).toHaveLength(2);
  expect([button("Attach a photo or file"), button("Remove Signed lease.pdf"), button("Sending…")].every((b) => b.disabled)).toBe(true);
  await act(async () => void fireEvent.keyDown(reply(), { key: "Enter" }));
  expect(sends()).toEqual(["id-Signed lease.pdf"]);
  await act(async () => answer());
  expect(tiles()).toEqual([]);
});

test("a pasted photo attaches, and pasted text pastes as usual", async () => {
  macWith();
  replyBox(112);
  const photo = new File(["png"], "", { type: "image/png" });
  const pastedPhoto = fireEvent.paste(reply(), { clipboardData: { files: [photo] } });
  const pastedText = fireEvent.paste(reply(), { clipboardData: { files: [] } });
  await waitFor(() => expect(tiles()).toEqual(["Pasted photo.png"]));
  expect([pastedPhoto, pastedText]).toEqual([false, true]);
});

test("a file dragged over the reply shows Drop to attach, and dropping it attaches it", async () => {
  macWith();
  replyBox(113);
  const box = document.querySelector(".inbox-reply")!;
  const dataTransfer = { types: ["Files"], files: [lease()] };
  fireEvent.dragOver(box, { dataTransfer });
  expect(screen.getByText("Drop to attach")).toBeTruthy();
  await act(async () => void fireEvent.drop(box, { dataTransfer }));
  expect(screen.queryByText("Drop to attach")).toBeNull();
  expect(tiles()).toEqual(["Signed lease.pdf"]);
  fireEvent.dragOver(box, { dataTransfer: { types: ["text/plain"], files: [] } });
  expect(screen.queryByText("Drop to attach")).toBeNull();
});

test("Drop to attach goes when the file leaves the reply, not when it moves within it; dropped text attaches nothing", async () => {
  macWith();
  replyBox(115);
  const box = document.querySelector(".inbox-reply")!;
  fireEvent.dragOver(box, { dataTransfer: { types: ["Files"], files: [lease()] } });
  // jsdom has no DragEvent, and its plain Event has no relatedTarget.
  const leaveTo = (to: Element) => fireEvent(box, new MouseEvent("dragleave", { bubbles: true, relatedTarget: to }));
  leaveTo(reply());
  expect(screen.getByText("Drop to attach")).toBeTruthy();
  leaveTo(document.body);
  expect(screen.queryByText("Drop to attach")).toBeNull();
  await act(async () => void fireEvent.drop(box, { dataTransfer: { types: ["text/plain"], files: [] } }));
  expect(tiles()).toEqual([]);
});

test("while sending, a dragged file does not show Drop to attach, and dropping it attaches nothing", async () => {
  let answer = () => {};
  macWith({ send_inbox_file: () => new Promise<void>((r) => (answer = r)) });
  replyBox(116);
  await attach(lease());
  await press("Send");
  const box = document.querySelector(".inbox-reply")!;
  const dataTransfer = { types: ["Files"], files: [notes()] };
  fireEvent.dragOver(box, { dataTransfer });
  expect(screen.queryByText("Drop to attach")).toBeNull();
  await act(async () => void fireEvent.drop(box, { dataTransfer }));
  expect(tiles()).toEqual(["Signed lease.pdf"]);
  await act(async () => answer());
});

test("a large file goes to the Mac in parts of 1 MiB, each at the byte where the last ended", async () => {
  macWith();
  replyBox(114);
  await attach(new File([new Uint8Array(2.5 * 1024 * 1024)], "Site photo.heic"));
  await waitFor(() => expect(calls("add_outgoing_file_part").map((a) => (a as { offset: number }).offset)).toEqual([0, 1024 * 1024, 2 * 1024 * 1024]));
});
