import { fireEvent, render, screen } from "@testing-library/react";
import { expect, test, vi } from "vitest";
import { QueueOpenButton } from "./QueueOpenButton";

test("the queue button shows its items in outline and the unread conversations in orange, and names both", () => {
  const onOpen = vi.fn();
  const { rerender } = render(<QueueOpenButton name="Alpha" queue={5} collabUnread={2} open={false} onOpen={onOpen} />);
  const button = screen.getByRole("button", { name: "Queue of Alpha, 2 unread conversations" });
  expect(button.querySelector(".queue-count")!.textContent).toBe("5");
  expect(button.querySelector(".collab-unread")!.textContent).toBe("2");
  fireEvent.click(button);
  expect(onOpen).toHaveBeenCalled();
  rerender(<QueueOpenButton name="Alpha" queue={0} collabUnread={0} open onOpen={onOpen} />);
  expect(screen.getByRole("button", { name: "Queue of Alpha" }).querySelector(".collab-unread, .queue-count")).toBeNull();
});
