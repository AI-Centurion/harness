// The dialog that asks the owner about a device whose pairing link was used already or too old, and DevicePrompt,
// which shows it.
import { act, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { expect, test, vi } from "vitest";
import { DevicePrompt, NewDeviceDialog } from "../dialogs";
import { type Device, OWNER } from "../sharing";
import { DEVICES, GUEST_ME, OWNER_ME } from "../mock/shared";
import { backend, button, calls, dialog, stubDialogs } from "../sharing.helpers";

stubDialogs();
const request = (over: Partial<Device> = {}): Device => ({ key: "k-new", name: "Will's iPad", access: "asking", added_at: "2026-12-01T10:00:00Z", ...over });

function deviceDialog(devices: Device[] = [request(), DEVICES[0], request({ key: "k-pc", name: "Office PC", access: "read" }), request({ key: "k-no", name: "Old phone", access: "refused" })]) {
  const onDone = vi.fn();
  const onClose = vi.fn();
  render(<NewDeviceDialog request={devices[0]} devices={devices} me={OWNER_ME} onDone={onDone} onClose={onClose} />);
  return { onDone, onClose };
}

test("the new-device dialog shows the device and the owner's devices that have access", () => {
  deviceDialog();
  expect(dialog().open).toBe(true);
  expect(screen.getByText("Will's iPad")).toBeTruthy();
  expect(screen.getByText(/^asked .*, with a pairing link that was used already or too old$/)).toBeTruthy();
  expect(screen.getByText("wills-mbp · full access")).toBeTruthy();
  expect(screen.getByText(/^added .* · full access$/)).toBeTruthy();
  expect(screen.getByText(/^added .* · read access$/)).toBeTruthy();
  expect(screen.queryByText("Old phone")).toBeNull();
});

test("This Mac needs no name when phone access is off", () => {
  render(<NewDeviceDialog request={request()} devices={[request()]} me={OWNER} onDone={() => {}} onClose={() => {}} />);
  expect(screen.getByText("full access")).toBeTruthy();
});

test.each([
  ["Allow read access", "read"],
  ["Allow full access", "full"],
  ["Refuse", "refused"],
])("%s sends the device's key with %s access, and closes", async (label, access) => {
  const { onDone, onClose } = deviceDialog();
  fireEvent.click(button(label));
  await waitFor(() => expect(onClose).toHaveBeenCalled());
  expect(calls("decide_device")).toEqual([{ key: "k-new", access }]);
  expect(onDone).toHaveBeenCalled();
});

test("Remove takes away a device with access, keeping the dialog open", async () => {
  const { onDone, onClose } = deviceDialog();
  fireEvent.click(button("Remove Will's iPhone"));
  await waitFor(() => expect(onDone).toHaveBeenCalledTimes(1));
  fireEvent.click(button("Remove Office PC"));
  await waitFor(() => expect(onDone).toHaveBeenCalledTimes(2));
  expect(calls("remove_device")).toEqual([{ key: "k-wills-iphone" }, { key: "k-pc" }]);
  expect(onClose).not.toHaveBeenCalled();
});

test("a failed answer shows its error, and Escape cannot close the dialog while an answer runs", async () => {
  let finish!: () => void;
  backend({ decide_device: () => new Promise<void>((_, reject) => (finish = () => reject("gone"))) });
  const { onClose } = deviceDialog();
  fireEvent.click(button("Refuse"));
  const e = new Event("cancel", { cancelable: true });
  fireEvent(dialog(), e);
  expect(e.defaultPrevented).toBe(true);
  await act(async () => finish());
  expect(screen.getByText("gone")).toBeTruthy();
  expect(onClose).not.toHaveBeenCalled();
  expect(button("Refuse").disabled).toBe(false);
});

test("DevicePrompt asks the owner about a waiting device until answered", async () => {
  let devices = [request()];
  backend({ list_devices: () => devices, decide_device: () => (devices = [request({ access: "read" })]) });
  render(<DevicePrompt me={OWNER_ME} />);
  // The prompt's text is there before its dialog opens; its buttons can be pressed only once it is open.
  fireEvent.click(await screen.findByRole("button", { name: "Allow read access" }));
  await waitFor(() => expect(screen.queryByText("A device wants access")).toBeNull());
});

test("DevicePrompt asks nothing on a read-only window", async () => {
  backend({ list_devices: () => [request()] });
  render(<DevicePrompt me={GUEST_ME} />);
  await act(async () => {});
  expect(calls("list_devices")).toHaveLength(0);
  expect(document.querySelector("dialog")).toBeNull();
});
