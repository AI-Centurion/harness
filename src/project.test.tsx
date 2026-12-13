// The name field used to create and rename projects and sessions: Enter and a click out save, Escape cancels.
import { act, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, expect, test, vi } from "vitest";
import { NameField } from "./project";

afterEach(() => {
  vi.restoreAllMocks();
});

function field({ initial, result = null }: { initial?: string; result?: string | null } = {}) {
  const onSubmit = vi.fn(async (_name: string) => result);
  const onCancel = vi.fn();
  render(<NameField id="name" label="Project name" initial={initial} onSubmit={onSubmit} onCancel={onCancel} />);
  const input = screen.getByRole("textbox", { name: "Project name" }) as HTMLInputElement;
  return { input, onSubmit, onCancel };
}

const type = (input: HTMLInputElement, value: string) => fireEvent.change(input, { target: { value } });
// fireEvent returns false when a handler called preventDefault.
const press = async (input: HTMLInputElement, key: string, init: KeyboardEventInit = {}) => {
  let allowed = true;
  await act(async () => {
    allowed = fireEvent.keyDown(input, { key, ...init });
  });
  return allowed;
};
const blur = async (input: HTMLInputElement, windowFocused = true) => {
  vi.spyOn(document, "hasFocus").mockReturnValue(windowFocused);
  await act(async () => {
    fireEvent.blur(input);
  });
};

test("starts with the initial name, focused and selected, and no error", () => {
  const { input } = field({ initial: "Old" });
  expect(input.value).toBe("Old");
  expect(input.id).toBe("name");
  expect(document.activeElement).toBe(input);
  expect([input.selectionStart, input.selectionEnd]).toEqual([0, 3]);
  expect(input.getAttribute("aria-invalid")).toBeNull();
  expect(input.getAttribute("aria-describedby")).toBeNull();
  expect(document.querySelector(".error")).toBeNull();
});

test("starts empty without an initial name", () => {
  expect(field().input.value).toBe("");
});

test("Enter submits the typed name once, and a second Enter does nothing", async () => {
  const { input, onSubmit, onCancel } = field();
  type(input, "New");
  expect(await press(input, "Enter")).toBe(false);
  expect(onSubmit).toHaveBeenCalledTimes(1);
  expect(onSubmit).toHaveBeenCalledWith("New");
  expect(await press(input, "Enter")).toBe(false);
  await blur(input);
  expect(onSubmit).toHaveBeenCalledTimes(1);
  expect(onCancel).not.toHaveBeenCalled();
  expect(document.querySelector(".error")).toBeNull();
});

test("a rejected name shows the error, marks the field invalid, and Enter can try again", async () => {
  const { input, onSubmit } = field({ result: "Name taken" });
  type(input, "Dup");
  await press(input, "Enter");
  const error = screen.getByText("Name taken");
  expect(error.id).toBe("name-error");
  expect(error.className).toBe("error");
  expect(input.getAttribute("aria-invalid")).toBe("true");
  expect(input.getAttribute("aria-describedby")).toBe("name-error");
  await press(input, "Enter");
  expect(onSubmit).toHaveBeenCalledTimes(2);
});

test("Enter while an input method is composing does not submit", async () => {
  const { input, onSubmit } = field();
  type(input, "New");
  expect(await press(input, "Enter", { isComposing: true })).toBe(true);
  expect(onSubmit).not.toHaveBeenCalled();
});

test("Escape cancels, and the click out that follows does not save", async () => {
  const { input, onSubmit, onCancel } = field({ initial: "Old" });
  type(input, "New");
  expect(await press(input, "Escape")).toBe(false);
  expect(onCancel).toHaveBeenCalledTimes(1);
  await blur(input);
  expect(onCancel).toHaveBeenCalledTimes(1);
  expect(onSubmit).not.toHaveBeenCalled();
});

test("other keys do nothing", async () => {
  const { input, onSubmit, onCancel } = field();
  expect(await press(input, "a")).toBe(true);
  expect(onSubmit).not.toHaveBeenCalled();
  expect(onCancel).not.toHaveBeenCalled();
});

test("clicking out with a changed name saves it", async () => {
  const { input, onSubmit, onCancel } = field({ initial: "Old" });
  type(input, " New ");
  await blur(input);
  expect(onSubmit).toHaveBeenCalledWith(" New ");
  expect(onCancel).not.toHaveBeenCalled();
});

test("clicking out with an empty name cancels", async () => {
  const { input, onSubmit, onCancel } = field({ initial: "Old" });
  type(input, "   ");
  await blur(input);
  expect(onCancel).toHaveBeenCalledTimes(1);
  expect(onSubmit).not.toHaveBeenCalled();
  await blur(input);
  expect(onCancel).toHaveBeenCalledTimes(1);
});

test("clicking out with the name unchanged but for spaces cancels", async () => {
  const { input, onSubmit, onCancel } = field({ initial: "Old" });
  type(input, " Old ");
  await blur(input);
  expect(onCancel).toHaveBeenCalledTimes(1);
  expect(onSubmit).not.toHaveBeenCalled();
});

test("the window losing focus keeps the edit", async () => {
  const { input, onSubmit, onCancel } = field({ initial: "Old" });
  type(input, "New");
  await blur(input, false);
  expect(onSubmit).not.toHaveBeenCalled();
  expect(onCancel).not.toHaveBeenCalled();
  expect(input.value).toBe("New");
});
