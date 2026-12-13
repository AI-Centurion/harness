import { act, fireEvent, render, screen } from "@testing-library/react";
import { beforeEach, expect, test, vi } from "vitest";
import { SettingsForm } from "./settings";

// What the form shows and allows while its save runs.

beforeEach(() => {
  HTMLDialogElement.prototype.showModal = function () {
    this.open = true;
  };
  HTMLDialogElement.prototype.close = function () {
    this.open = false;
    this.dispatchEvent(new Event("close"));
  };
});

function setup(save: (values: string) => Promise<unknown>) {
  const onClose = vi.fn();
  render(
    <SettingsForm title="Things" load={async () => "v"} save={save} onClose={onClose}>
      {() => null}
    </SettingsForm>,
  );
  return onClose;
}

const button = (name: string) => screen.getByRole("button", { hidden: true, name }) as HTMLButtonElement;
const dialog = () => document.querySelector("dialog")!;

async function loaded() {
  await act(async () => {});
}

test("while saving, Save reads Saving…, both buttons are off, a second click and Escape do nothing", async () => {
  let finish!: () => void;
  const save = vi.fn(() => new Promise<void>((resolve) => (finish = resolve)));
  const onClose = setup(save);
  await loaded();

  await act(async () => fireEvent.click(button("Save")));
  expect(button("Saving…").disabled).toBe(true);
  expect(button("Cancel").disabled).toBe(true);

  await act(async () => button("Saving…").click());
  expect(save).toHaveBeenCalledTimes(1);

  const escape = new Event("cancel", { cancelable: true });
  dialog().dispatchEvent(escape);
  expect(escape.defaultPrevented).toBe(true);
  expect(onClose).not.toHaveBeenCalled();

  await act(async () => finish());
  expect(onClose).toHaveBeenCalledTimes(1);
});

test("a failed save shows the error and turns both buttons back on", async () => {
  setup(() => Promise.reject("disk full"));
  await loaded();

  await act(async () => fireEvent.click(button("Save")));
  expect(screen.getByText("disk full")).toBeTruthy();
  expect(button("Save").disabled).toBe(false);
  expect(button("Cancel").disabled).toBe(false);
});

test("Escape closes the dialog when no save runs", async () => {
  setup(async () => {});
  await loaded();
  const escape = new Event("cancel", { cancelable: true });
  dialog().dispatchEvent(escape);
  expect(escape.defaultPrevented).toBe(false);
});

test("Save stays off until the values have loaded", () => {
  setup(async () => {});
  expect(button("Save").disabled).toBe(true);
});
