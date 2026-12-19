import { act, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { expect, test, vi } from "vitest";
import { backend, button, calls } from "../chat/chat.helpers";
import { SLACK_THREADS, slackAnswers } from "../mock/slack";
import { SlackReply } from "./SlackReply";

const [BILLING_THREAD, ANN_DM] = SLACK_THREADS;

test("Send posts the reply to the tab's conversation, empties the box and reads the messages again; nothing posts before", async () => {
  const answers = slackAnswers(true);
  answers.slack_sign_in();
  backend(answers);
  const onSent = vi.fn();
  render(<SlackReply thread={BILLING_THREAD} onSent={onSent} />);
  expect(button("Send").disabled).toBe(true);
  fireEvent.change(screen.getByRole("textbox", { name: "Reply" }), { target: { value: "looking now" } });
  expect(calls("slack_post_reply")).toEqual([]);
  fireEvent.click(button("Send"));
  await waitFor(() => expect(calls("slack_post_reply")).toEqual([{ id: 1, text: "looking now", images: [] }]));
  await waitFor(() => expect((screen.getByRole("textbox", { name: "Reply" }) as HTMLInputElement).value).toBe(""));
  expect(onSent).toHaveBeenCalledTimes(1);
  expect(answers.slack_thread_messages({ id: 1 }).at(-1)).toMatchObject({ user: "U0ME", name: "me", text: "looking now", mention: false });
});

test("a reply that Slack refuses stays in the box with why", async () => {
  backend({ slack_post_reply: () => Promise.reject("Slack refused chat.postMessage: not_in_channel") });
  const onSent = vi.fn();
  render(<SlackReply thread={ANN_DM} onSent={onSent} />);
  const box = screen.getByRole("textbox", { name: "Reply" }) as HTMLInputElement;
  expect(box.placeholder).toBe("Reply to ann");
  fireEvent.change(box, { target: { value: "yes" } });
  fireEvent.click(button("Send"));
  expect((await screen.findByRole("alert")).textContent).toBe("Slack refused chat.postMessage: not_in_channel");
  expect(box.value).toBe("yes");
  expect(onSent).not.toHaveBeenCalled();
});

const SAVED = "/Users/me/Library/Application Support/dev.harness.desktop/attachments/chart.png";
const png = (name: string) => new File([new Uint8Array([1, 2, 3])], name, { type: "image/png" });

test("a pasted image blocks Send while it uploads, then posts with no text; an image the Mac refused is left out", async () => {
  URL.createObjectURL = vi.fn(() => "blob:1");
  URL.revokeObjectURL = vi.fn();
  let save!: (path: string) => void;
  let post!: () => void;
  let saves = 0;
  backend({
    save_attachment: () => (++saves === 1 ? new Promise((r) => (save = r)) : Promise.reject("This image is larger than 10 MB.")),
    slack_post_reply: () => new Promise<void>((r) => (post = r)),
  });
  render(<SlackReply thread={BILLING_THREAD} />);
  const form = document.querySelector("form.slack-reply")!;
  expect(fireEvent.dragOver(form)).toBe(false);
  fireEvent.paste(screen.getByRole("textbox", { name: "Reply" }), { clipboardData: { files: [png("chart.png"), png("huge.png")] } });
  await waitFor(() => expect(saves).toBe(2));
  expect(button("Uploading…").disabled).toBe(true);
  await act(async () => save(SAVED));
  fireEvent.click(button("Send"));
  expect(button("Sending…").disabled).toBe(true);
  expect(calls("slack_post_reply")).toEqual([{ id: 1, text: "", images: [SAVED] }]);
  await act(async () => post());
  await waitFor(() => expect(button("Send").disabled).toBe(true));
});
