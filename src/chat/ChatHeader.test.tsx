import { fireEvent, screen } from "@testing-library/react";
import { expect, test, vi } from "vitest";
import { OWNER_ME } from "../mock/shared";
import { button, stub, chat, header } from "./chat.helpers";

test("a click anywhere on the header folds the chat, and a press that moves less than 4 pixels is still a click", () => {
  const shared = stub();
  const head = header(shared);
  fireEvent.click(head);
  expect(shared.fold.toggle).toHaveBeenCalledTimes(1);
  fireEvent.pointerDown(head, { button: 0, clientY: 500 });
  fireEvent.pointerMove(head, { clientY: 497 });
  fireEvent.pointerUp(head);
  fireEvent.click(head);
  expect(shared.fold.toggle).toHaveBeenCalledTimes(2);
  expect(document.getElementById("chat")!.style.height).toBe("");
  expect(localStorage.getItem("chatHeight")).toBeNull();
});

test("dragging the header captures the pointer from the press, resizes the chat and keeps the height, without folding it", () => {
  const shared = stub();
  const head = header(shared);
  fireEvent.pointerDown(head, { button: 0, clientY: 500, pointerId: 1 });
  expect(head.setPointerCapture).toHaveBeenCalledWith(1);
  fireEvent.pointerMove(head, { clientY: 400, pointerId: 1 });
  expect(document.body.classList.contains("resizing")).toBe(true);
  expect(document.getElementById("chat")!.style.height).toBe("400px");
  fireEvent.pointerMove(head, { clientY: 650, pointerId: 1 });
  expect(document.getElementById("chat")!.style.height).toBe("150px");
  fireEvent.pointerUp(head, { pointerId: 1 });
  fireEvent.click(head);
  expect(shared.fold.toggle).not.toHaveBeenCalled();
  expect(document.body.classList.contains("resizing")).toBe(false);
  expect(localStorage.getItem("chatHeight")).toBe("150");
  fireEvent.click(head);
  expect(shared.fold.toggle).toHaveBeenCalledTimes(1);
});

test("a dragged height stays between 120 pixels and the window less 120", () => {
  const head = header(stub());
  fireEvent.pointerDown(head, { button: 0, clientY: 500 });
  fireEvent.pointerMove(head, { clientY: 500 + 1000 });
  expect(document.getElementById("chat")!.style.height).toBe("120px");
  fireEvent.pointerMove(head, { clientY: -5000 });
  expect(document.getElementById("chat")!.style.height).toBe(`${innerHeight - 120}px`);
  fireEvent.pointerCancel(head);
  expect(document.body.classList.contains("resizing")).toBe(false);
});

test("dragging the folded header up opens the chat at the dragged height; dragging it down does nothing", () => {
  const shared = stub({ fold: { open: false, toggle: vi.fn(), show: vi.fn() } });
  const head = header(shared, 24);
  fireEvent.pointerDown(head, { button: 0, clientY: 500 });
  fireEvent.pointerMove(head, { clientY: 520 });
  fireEvent.pointerUp(head);
  expect(shared.fold.toggle).not.toHaveBeenCalled();
  expect(localStorage.getItem("chatHeight")).toBeNull();
  fireEvent.pointerDown(head, { button: 0, clientY: 500 });
  fireEvent.pointerMove(head, { clientY: 200 });
  expect(shared.fold.toggle).toHaveBeenCalledTimes(1);
  fireEvent.pointerUp(head);
  expect(localStorage.getItem("chatHeight")).toBe("324");
});

test("a drag that ends with no click lets the next click fold the chat", () => {
  const shared = stub();
  const head = header(shared);
  fireEvent.pointerDown(head, { button: 0, clientY: 500 });
  fireEvent.pointerMove(head, { clientY: 400 });
  fireEvent.pointerUp(head);
  fireEvent.pointerDown(head, { button: 0, clientY: 500 });
  fireEvent.pointerUp(head);
  fireEvent.click(head);
  expect(shared.fold.toggle).toHaveBeenCalledTimes(1);
});

test("the header does not drag from a right press, from New chat, or with no press", () => {
  const head = header(stub());
  fireEvent.pointerMove(head, { clientY: 100 });
  fireEvent.pointerDown(head, { button: 2, clientY: 500 });
  fireEvent.pointerMove(head, { clientY: 100 });
  fireEvent.pointerDown(button("New chat"), { button: 0, clientY: 500 });
  fireEvent.pointerMove(head, { clientY: 100 });
  expect(document.getElementById("chat")!.style.height).toBe("");
  expect(head.setPointerCapture).not.toHaveBeenCalled();
});

test("the drawer's header neither folds nor drags", () => {
  const shared = stub();
  chat(shared, OWNER_ME, { drawer: true });
  const head = document.querySelector(".chat-head") as HTMLElement;
  fireEvent.pointerDown(head, { button: 0, clientY: 500 });
  fireEvent.pointerMove(head, { clientY: 100 });
  fireEvent.click(head);
  expect(shared.fold.toggle).not.toHaveBeenCalled();
  expect(document.getElementById("chat")!.style.height).toBe("");
});

test("the drawer's heading is plain text, its body always open, with no handle and no kept height; on a desktop its people can still be added", () => {
  localStorage.setItem("chatHeight", "300");
  chat(stub({ fold: { open: false, toggle: vi.fn(), show: vi.fn() } }), OWNER_ME, { drawer: true });
  expect(screen.getByRole("heading", { name: "Collaborate" }).querySelector("button")).toBeNull();
  expect(document.getElementById("chat-body")!.getAttribute("data-open")).toBe("true");
  expect(screen.queryByRole("separator")).toBeNull();
  expect(document.getElementById("chat")!.className).toBe("chat drawer");
  expect(document.getElementById("chat")!.style.height).toBe("");
  fireEvent.click(button("People in Queue jump: 4"));
  expect(button("Add people")).toBeTruthy();
});
