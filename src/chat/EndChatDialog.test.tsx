import { act, fireEvent, screen, within } from "@testing-library/react";
import { expect, test } from "vitest";
import { backend, calls, button, stub, chat } from "./chat.helpers";

const endDialog = () => document.querySelector("dialog[aria-labelledby='end-chat-title']") as HTMLDialogElement | null;

test("End chat asks first, naming the chat and all it deletes, and Cancel ends nothing", () => {
  const shared = stub();
  chat(shared);
  const end = button("End Queue jump");
  fireEvent.click(end);
  const dialog = endDialog()!;
  expect(dialog.open).toBe(true);
  expect(within(dialog).getByRole("heading").textContent).toBe("End Queue jump?");
  const effects = [...dialog.querySelectorAll("li")].map((l) => l.textContent);
  expect(effects).toEqual([
    "deletes every message in the chat",
    "stops the chat's Claude, so its next @Claude starts a new one that knows nothing of this chat",
    "removes every invite to the chat, so the people you invited can no longer read its projects",
  ]);
  fireEvent.click(within(dialog).getByRole("button", { name: "Cancel" }));
  expect(endDialog()).toBeNull();
  expect(calls("end_chat")).toEqual([]);
  expect(shared.reload).not.toHaveBeenCalled();
  expect(document.activeElement).toBe(end);
});

test("confirming ends the open chat, reloads the chats and closes the dialog; Escape cannot close it while it ends", async () => {
  let finish = () => {};
  backend({ end_chat: () => new Promise<void>((r) => (finish = r)) });
  const shared = stub();
  chat(shared);
  fireEvent.click(button("End Queue jump"));
  const dialog = endDialog()!;
  const cancel = new Event("cancel", { cancelable: true });
  dialog.dispatchEvent(cancel);
  expect(cancel.defaultPrevented).toBe(false);
  fireEvent.click(within(dialog).getByRole("button", { name: "End chat" }));
  expect(within(dialog).getByRole("button", { name: "Ending…" })).toBeTruthy();
  expect((within(dialog).getByRole("button", { name: "Cancel" }) as HTMLButtonElement).disabled).toBe(true);
  const during = new Event("cancel", { cancelable: true });
  dialog.dispatchEvent(during);
  expect(during.defaultPrevented).toBe(true);
  await act(async () => finish());
  expect(calls("end_chat")).toEqual([{ chat: 1 }]);
  expect(shared.reload).toHaveBeenCalledTimes(1);
  expect(endDialog()).toBeNull();
});

test("when ending fails, the dialog stays open and the chat shows why", async () => {
  backend({
    end_chat: () => {
      throw "database is locked";
    },
  });
  chat(stub());
  fireEvent.click(button("End Queue jump"));
  const dialog = endDialog()!;
  await act(async () => fireEvent.click(within(dialog).getByRole("button", { name: "End chat" })));
  expect(endDialog()!.open).toBe(true);
  expect((within(dialog).getByRole("button", { name: "End chat" }) as HTMLButtonElement).disabled).toBe(false);
  expect(screen.getByRole("alert").textContent).toBe("database is locked");
});
