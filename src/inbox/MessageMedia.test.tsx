// A message's photo, voice note, video or document.
import { act, fireEvent, render, screen } from "@testing-library/react";
import { expect, test, vi } from "vitest";
import { backend, calls } from "../chat/chat.helpers";
import { inboxAnswers } from "../mock/inbox";
import { MessageMedia } from "./MessageMedia";
import type { Message } from "./types";

const show = (id: number, more: Partial<Message>) => render(<MessageMedia message={{ ...inboxAnswers.inbox_messages()[0], id, ...more }} onLoad={vi.fn()} />);
const press = async (name: string) => act(async () => void fireEvent.click(screen.getByRole("button", { name })));

test("a voice note and a video are fetched only once pressed", async () => {
  backend({ inbox_attachment: () => "data:audio/ogg;base64,AA==" });
  show(801, { kind: "audio" });
  show(802, { kind: "video" });
  expect(calls("inbox_attachment")).toEqual([]);
  await press("▶ Voice note");
  expect(document.querySelector("audio")!.getAttribute("src")).toBe("data:audio/ogg;base64,AA==");
  await press("Video");
  expect(document.querySelector("video")).not.toBeNull();
});

test("media that could not be fetched says why, and can be tried again", async () => {
  backend({ inbox_attachment: () => Promise.reject("WhatsApp no longer has this file.") });
  show(803, { kind: "audio" });
  await press("▶ Voice note");
  expect(screen.getByText("WhatsApp no longer has this file.")).toBeTruthy();
  backend({ inbox_attachment: () => "data:audio/ogg;base64,AA==" });
  await press("▶ Voice note");
  expect(document.querySelector("audio")).not.toBeNull();
});

test("a document shows its name, and a text has no media", () => {
  expect(show(804, { kind: "document", file_name: "Lease.pdf" }).container.textContent).toBe("📄 Lease.pdf");
  expect(show(805, { kind: "text" }).container.textContent).toBe("");
});
