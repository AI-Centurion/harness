import { act, cleanup, fireEvent, render, screen } from "@testing-library/react";
import { beforeEach, expect, test, vi } from "vitest";
import { Handler, calls, later, load, settle, button, dialog, RemoteStatus, status, phone } from "./phone.helpers";

// Whether the Mac answered, as the welcome steps read it through transport's `connection`. The phone build is the one
// that keeps Chrome's install prompt, so isRemote is on here; invoke stays Tauri's mocked one.
const mac = vi.hoisted(() => ({ reachable: true, listeners: new Set<() => void>() }));

vi.mock("../transport", async (original) => ({
  ...(await original<typeof import("../transport")>()),
  isRemote: true,
  connection: {
    reachable: () => mac.reachable,
    subscribe: (l: () => void) => (mac.listeners.add(l), () => void mac.listeners.delete(l)),
  },
}));

beforeEach(() => {
  mac.reachable = true;
});

async function pairDialog(over: Record<string, Handler> = {}) {
  const { PairPhoneDialog } = await load({}, { push_phones: () => [], list_devices: () => [], ...over });
  const onClose = vi.fn();
  const view = render(<PairPhoneDialog onClose={onClose} />);
  await settle();
  return { ...view, onClose };
}

const LINK = "https://harness-relay.x.workers.dev/m/room/#pair=";
const buttons = () => screen.getAllByRole("button").map((b) => b.getAttribute("aria-label") ?? b.textContent);
const accessSwitch = () => screen.queryByRole("switch") as HTMLInputElement | null;

test("Pair phone opens as a modal and shows nothing more until the Mac answers", async () => {
  const answer = later<RemoteStatus>();
  await pairDialog({ remote_access: () => answer.promise });
  expect(dialog().open).toBe(true);
  expect(buttons()).toEqual(["Close", "Help: Phone access"]);
  expect(accessSwitch()).toBeNull();
  expect(screen.queryByRole("status")).toBeNull();
});

test("with phone access off, Pair phone shows only the switch that turns it on", async () => {
  let on = false;
  await pairDialog({ remote_access: () => status({ on }), set_remote_access: (a: { on: boolean }) => status({ on: (on = a.on) }) });
  expect(accessSwitch()?.checked).toBe(false);
  screen.getByText("Switch on to pair a phone");
  expect(screen.queryByText("Pair a new phone")).toBeNull();
  expect(screen.queryByText("Phones getting notifications")).toBeNull();
  fireEvent.click(accessSwitch()!);
  await settle();
  expect(calls("set_remote_access")).toEqual([{ on: true }]);
  expect(accessSwitch()?.checked).toBe(true);
  screen.getByText("Pair a new phone");
});

test("with phone access on, Pair phone shows a QR code for a full-access pairing link, and the relay link", async () => {
  await pairDialog({ remote_access: () => status(), pairing_link: (a: { access: string }) => `${LINK}${a.access}` });
  const svg = screen.getByRole("img", { name: "QR code for pairing your phone" });
  expect(svg.getAttribute("viewBox")).toMatch(/^0 0 \d+ \d+$/);
  expect(calls("pairing_link")).toEqual([{ access: "full" }]);
  expect(screen.getByText(`${LINK}full`).tagName).toBe("CODE");
  expect(screen.getByRole("status").textContent).toBe("Connected");
  screen.getByText("harness-relay.x.workers.dev");
  expect(screen.queryByRole("radio")).toBeNull();
  screen.getByText(/^On the phone, in Harness/);
  screen.getByText("Paired devices");
  expect(buttons()).toEqual(["Close", "Help: Phone access", "New link", "Copy link"]);
});

test("New link makes a new full-access pairing link", async () => {
  let n = 0;
  await pairDialog({ remote_access: () => status(), pairing_link: (a: { access: string }) => `${LINK}${a.access}${++n}` });
  fireEvent.click(button("New link"));
  await settle();
  screen.getByText(`${LINK}full2`);
  expect(calls("pairing_link")).toEqual([{ access: "full" }, { access: "full" }]);
});

test("a pairing link that cannot be made shows why, with no QR code", async () => {
  await pairDialog({ remote_access: () => status(), pairing_link: () => Promise.reject("database is locked") });
  screen.getByText("database is locked");
  expect(screen.queryByRole("img", { name: "QR code for pairing your phone" })).toBeNull();
});

test("while the relay cannot be reached, Pair phone says why and when it tries again", async () => {
  await pairDialog({ remote_access: () => status({ relay: { state: "connecting", error: "timed out", retryIn: 8 } }) });
  expect(screen.getByRole("status").textContent).toBe("Reconnecting");
  screen.getByText("Cannot reach the relay (timed out). Trying again in 8 s.");
});

test("paired devices are listed, and Deauthorize takes one off", async () => {
  let devices = [{ key: "k1", name: "Will's iPhone", access: "full", added_at: "2026-12-01T12:00:00Z" }];
  await pairDialog({ remote_access: () => status(), list_devices: () => devices, remove_device: () => void (devices = []) });
  fireEvent.click(button("Deauthorize Will's iPhone"));
  await settle();
  expect(calls("remove_device")).toEqual([{ key: "k1" }]);
  expect(screen.queryByText("Will's iPhone")).toBeNull();
});

test("the switch turns phone access off", async () => {
  let on = true;
  await pairDialog({ remote_access: () => status({ on }), set_remote_access: (a: { on: boolean }) => status({ on: (on = a.on) }) });
  fireEvent.click(accessSwitch()!);
  await settle();
  expect(calls("set_remote_access")).toEqual([{ on: false }]);
  expect(accessSwitch()?.checked).toBe(false);
});

test("phones getting notifications are listed, and Remove takes one off and checks again", async () => {
  let phones = [phone(1, "iPhone (Safari)"), phone(2, "Android (Chrome)")];
  await pairDialog({
    remote_access: () => status(),
    push_phones: () => phones,
    remove_push_phone: (a: { id: number }) => void (phones = phones.filter((p) => p.id !== a.id)),
  });
  const added = `Added ${new Date("2026-12-01T12:00:00Z").toLocaleDateString(undefined, { day: "numeric", month: "short" })}`;
  const rows = [...screen.getByRole("region", { name: "Phones getting notifications" }).children];
  expect(rows.map((row) => row.querySelector(".settings-line-name")!.textContent)).toEqual([`iPhone (Safari)${added}`, `Android (Chrome)${added}`]);
  const checks = calls("remote_access").length;
  fireEvent.click(button("Remove iPhone (Safari)"));
  await settle();
  expect(calls("remove_push_phone")).toEqual([{ id: 1 }]);
  expect(calls("remote_access").length).toBe(checks + 1);
  expect(screen.queryByRole("button", { name: "Remove iPhone (Safari)" })).toBeNull();
  button("Remove Android (Chrome)");
});

test("a failed call shows its error until the next good answer, and a failed phone list keeps the last one", async () => {
  let failing = true;
  let phonesFail = false;
  await pairDialog({
    remote_access: () => status(),
    push_phones: () => {
      if (phonesFail) throw "no list";
      return [phone(1, "iPhone (Safari)")];
    },
    set_remote_access: () => {
      if (failing) throw "Could not save";
      return status({ on: false });
    },
  });
  phonesFail = true;
  fireEvent.click(accessSwitch()!);
  await settle();
  expect(screen.getByRole("alert").textContent).toBe("Could not save");
  button("Remove iPhone (Safari)");
  failing = false;
  fireEvent.click(accessSwitch()!);
  await settle();
  expect(screen.queryByRole("alert")).toBeNull();
});

test("Pair phone checks again every 5 seconds, and on close stops and gives focus back", async () => {
  const opener = document.createElement("button");
  document.body.append(opener);
  opener.focus();
  const every = vi.spyOn(globalThis, "setInterval");
  const stop = vi.spyOn(globalThis, "clearInterval");
  const { unmount, onClose } = await pairDialog({ remote_access: () => status() });
  expect(calls("remote_access").length).toBe(1);
  // The dialog's own check is the first to start; the device list starts its own once phone access shows as on.
  const first = every.mock.calls.findIndex(([, ms]) => ms === 5000);
  const [tick] = every.mock.calls[first];
  await act(async () => (tick as () => void)());
  expect(calls("remote_access").length).toBe(2);
  fireEvent.click(button("Close"));
  expect(onClose).toHaveBeenCalledTimes(1);
  opener.blur();
  unmount();
  expect(stop).toHaveBeenCalledWith(every.mock.results[first].value);
  expect(document.activeElement).toBe(opener);
  opener.remove();
});
