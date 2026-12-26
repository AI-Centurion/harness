import { act, fireEvent, render, screen } from "@testing-library/react";
import { expect, test, vi } from "vitest";
import { ItemChatButton } from "./ItemChatButton";
import { backend, calls, item, project, settle } from "./queue.helpers";

const chat = () => ({ error: null, onOpen: vi.fn(), onStart: vi.fn(async () => true) });

async function show(over: Parameters<typeof item>[0] = {}) {
  const c = chat();
  render(<ItemChatButton item={item({ id: 91, state: "stopped", description: "Round the totals", ...over })} projects={[project("p1", "Shop")]} chat={c} />);
  await settle();
  return c;
}

const chatButton = () => screen.getByRole("button", { name: "Chat" }) as HTMLButtonElement;

test("the Chat button is enabled, as no command runs on the item", async () => {
  await show();
  expect(chatButton().disabled).toBe(false);
});

test("it reads the item's brief itself and puts it in the message it starts", async () => {
  backend({ queue_brief: () => "Use banker's rounding" });
  const c = await show();
  expect(calls("queue_brief")).toEqual([{ id: 91 }]);
  fireEvent.click(chatButton());
  expect(c.onOpen).toHaveBeenCalledTimes(1);
  expect(document.querySelector(".chat-subject")!.textContent).toBe("T91 Round the totals");
  fireEvent.change(screen.getByRole("textbox"), { target: { value: "Why this way?" } });
  await act(async () => void fireEvent.click(screen.getByRole("button", { name: "Start" })));
  const [text] = c.onStart.mock.calls[0] as unknown as [string];
  expect(text).toContain("The brief:\nUse banker's rounding");
});
