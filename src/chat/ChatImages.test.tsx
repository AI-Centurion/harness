import { act, fireEvent, renderHook, screen, waitFor } from "@testing-library/react";
import { expect, test, vi } from "vitest";
import { GUEST_ME, OWNER_ME } from "../mock/shared";
import { phoneLayout, usePhone } from "../util";
import { backend, calls, button, stub, chat, saying } from "./chat.helpers";

// Images in the chat: saved on the Mac as they are added, sent as their paths after the text, and shown in the message.
const SAVED = "/Users/me/Library/Application Support/dev.harness.desktop/attachments/cat.png";

const png = () => new File([new Uint8Array([1, 2, 3])], "cat.png", { type: "image/png" });

const pasteImage = (files: File[]) => fireEvent.paste(screen.getByRole("textbox", { name: "Message" }), { clipboardData: { files } });

function withObjectUrls() {
  URL.createObjectURL = vi.fn(() => "blob:1");
  URL.revokeObjectURL = vi.fn();
}

test("a pasted image is saved, blocks Send while it uploads, and is sent as its path, with no text needed", async () => {
  withObjectUrls();
  let save!: (path: string) => void;
  backend({ save_attachment: () => new Promise((r) => (save = r)) });
  chat(stub());
  pasteImage([png()]);
  await waitFor(() => expect(calls("save_attachment")).toEqual([new Uint8Array([1, 2, 3])]));
  expect(button("Uploading…").disabled).toBe(true);
  await act(async () => save(SAVED));
  expect(screen.getByText("Ready")).toBeTruthy();
  fireEvent.click(button("Send"));
  await waitFor(() => expect(calls("post_chat")).toEqual([{ chat: 1, text: SAVED }]));
  await waitFor(() => expect(screen.queryByText("Ready")).toBeNull());
});

test("a guest pastes an image and sends it after their text", async () => {
  withObjectUrls();
  backend({ save_attachment: () => SAVED });
  chat(stub(), GUEST_ME);
  fireEvent.change(screen.getByRole("textbox", { name: "Message" }), { target: { value: "look" } });
  pasteImage([png()]);
  await screen.findByText("Ready");
  fireEvent.click(button("Send"));
  await waitFor(() => expect(calls("post_chat")).toEqual([{ chat: 1, text: `look\n\n${SAVED}` }]));
});

test("an image the Mac refuses says why and is not sent", async () => {
  withObjectUrls();
  backend({ save_attachment: () => Promise.reject("This image is larger than 10 MB.") });
  chat(stub(), GUEST_ME);
  pasteImage([png()]);
  expect((await screen.findByRole("alert")).textContent).toBe("Not added: This image is larger than 10 MB.");
  expect(button("Send").disabled).toBe(true);
});

test("pasting text leaves it to the field, and nothing is saved", () => {
  chat(stub());
  pasteImage([new File(["hi"], "notes.txt", { type: "text/plain" })]);
  expect(calls("save_attachment")).toEqual([]);
});

test("an image dropped on the message box is added; any other file dropped is left to the browser", async () => {
  withObjectUrls();
  backend({ save_attachment: () => SAVED });
  chat(stub());
  const form = screen.getByRole("textbox", { name: "Message" }).closest("form")!;
  expect(fireEvent.dragOver(form)).toBe(false);
  expect(fireEvent.drop(form, { dataTransfer: { files: [new File(["hi"], "notes.txt", { type: "text/plain" })] } })).toBe(true);
  expect(calls("save_attachment")).toEqual([]);
  expect(fireEvent.drop(form, { dataTransfer: { files: [png()] } })).toBe(false);
  await screen.findByText("Ready");
  fireEvent.click(button("Remove image 1"));
  expect(screen.queryByText("Ready")).toBeNull();
});

test("a message's images show under its text, read from the Mac, for the owner and for a guest", async () => {
  for (const me of [OWNER_ME, GUEST_ME]) {
    backend({ read_attachment: ({ name }: { name: string }) => `data:image/png;base64,${name}` });
    const { unmount } = chat(saying(`T12 broke\n\n${SAVED}`), me);
    const image = (await screen.findByRole("img", { name: "Sent image" })) as HTMLImageElement;
    expect(image.src).toBe("data:image/png;base64,cat.png");
    expect(screen.getByRole("link", { name: "T12" })).toBeTruthy();
    expect(screen.queryByText(SAVED)).toBeNull();
    unmount();
  }
});

test("a message of images alone has no text block", async () => {
  backend({ read_attachment: () => "data:image/png;base64,x" });
  chat(saying(SAVED));
  await screen.findByRole("img", { name: "Sent image" });
  expect(document.querySelector(".chat-text .md")).toBeNull();
});

test("the list scrolls to the bottom again once a message's image has loaded", async () => {
  backend({ read_attachment: () => "data:image/png;base64,x" });
  const scrollTo = vi.fn();
  HTMLElement.prototype.scrollTo = scrollTo;
  chat(saying(SAVED));
  const image = await screen.findByRole("img", { name: "Sent image" });
  scrollTo.mockClear();
  fireEvent.load(image);
  expect(scrollTo).toHaveBeenCalledTimes(1);
  delete (HTMLElement.prototype as Partial<HTMLElement>).scrollTo;
});

test("usePhone follows the phone layout", () => {
  const add = vi.spyOn(phoneLayout, "addEventListener");
  const remove = vi.spyOn(phoneLayout, "removeEventListener");
  const { result, unmount } = renderHook(() => usePhone());
  expect(result.current).toBe(false);
  expect(add).toHaveBeenCalledWith("change", expect.any(Function));
  unmount();
  expect(remove).toHaveBeenCalledWith("change", add.mock.calls[0][1]);
});
