import { fireEvent, render } from "@testing-library/react";
import { expect, test } from "vitest";
import { ChatDrawer } from "../chat";
import { button, PROJECTS, stub, drawer } from "./chat.helpers";

test("the open drawer has a backdrop that closes it", () => {
  const shared = drawer({ open: true });
  expect(document.getElementById("chat")!.className).toBe("chat drawer");
  fireEvent.click(document.querySelector(".chat-backdrop")!);
  expect(shared.setOpen).toHaveBeenCalledWith(false);
});

test("after a link out of the drawer, Back to chat reopens it", () => {
  const shared = drawer({ back: true });
  expect(document.getElementById("chat")).toBeNull();
  fireEvent.click(button("‹ Back to chat"));
  expect(shared.reopen).toHaveBeenCalled();
});

test("a closed drawer with no link followed shows nothing", () => {
  const { container } = render(<ChatDrawer shared={stub()} projects={PROJECTS} slackProjects={[]} onProject={() => {}} />);
  expect(container.innerHTML).toBe("");
});
