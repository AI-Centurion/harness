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
  const { PairPhoneDialog } = await load({}, { push_phones: () => [], ...over });
  const onClose = vi.fn();
  const view = render(<PairPhoneDialog onClose={onClose} />);
  await settle();
  return { ...view, onClose };
}

const accessSwitch = () => screen.queryByRole("switch") as HTMLInputElement | null;

test("Pair phone opens as a modal and shows nothing more until the Mac answers", async () => {
  const answer = later<RemoteStatus>();
  await pairDialog({ remote_access: () => answer.promise });
  expect(dialog().open).toBe(true);
  expect(screen.getAllByRole("button").map((b) => b.textContent)).toEqual(["Close"]);
  expect(accessSwitch()).toBeNull();
  expect(screen.queryByRole("status")).toBeNull();
});

test("with phone access off, Pair phone offers to turn it on", async () => {
  let on = false;
  await pairDialog({ remote_access: () => status({ on }), set_remote_access: (a: { on: boolean }) => status({ on: (on = a.on) }) });
  expect(accessSwitch()).toBeNull();
  expect(screen.queryByText("Phones getting notifications")).toBeNull();
  fireEvent.click(button("Turn on phone access"));
  await settle();
  expect(calls("set_remote_access")).toEqual([{ on: true }]);
  expect(accessSwitch()?.checked).toBe(true);
  expect(screen.queryByRole("button", { name: "Turn on phone access" })).toBeNull();
});

test("with phone access on over HTTPS, Pair phone shows the code, address, token and install hint", async () => {
  await pairDialog({ remote_access: () => status(), push_phones: () => [] });
  const svg = screen.getByRole("img", { name: "QR code for pairing your phone" });
  expect(svg.getAttribute("viewBox")).toMatch(/^0 0 \d+ \d+$/);
  expect(screen.getByText("https://mac.tail.ts.net").tagName).toBe("STRONG");
  expect(screen.getByText("0123456789abcdef0123456789abcdef").tagName).toBe("CODE");
  screen.getByText(/^Android: to keep it on the home screen/);
  expect(screen.queryByRole("status")).toBeNull();
  screen.getByText(/^None\. On the phone, in Harness/);
  expect(screen.getAllByRole("button").map((b) => b.textContent)).toEqual(["Make a new token", "Close"]);
});

test("without HTTPS, Pair phone shows the plain address and says why it cannot be installed", async () => {
  await pairDialog({ remote_access: () => status({ https_url: null, https_error: "Turn on HTTPS certificates in Tailscale." }) });
  screen.getByText("http://mac.tail.ts.net:4000");
  expect(screen.getByRole("status").textContent).toBe("Not HTTPS, so it cannot be installed as an app on the phone. Turn on HTTPS certificates in Tailscale.");
  expect(screen.queryByText(/^Android:/)).toBeNull();
});

test("with no address, Pair phone shows the Mac's error, or that Tailscale is not running", async () => {
  await pairDialog({ remote_access: () => status({ url: null, https_url: null, error: "Tailscale is logged out." }) });
  expect(screen.getByRole("status").textContent).toBe("Tailscale is logged out.");
  expect(screen.queryByRole("img")).toBeNull();
  expect(screen.queryByText("Phones getting notifications")).toBeNull();
  expect(accessSwitch()?.checked).toBe(true);
  cleanup();
  await pairDialog({ remote_access: () => status({ url: null, https_url: null }) });
  expect(screen.getByRole("status").textContent).toBe(
    "Tailscale is not running on this Mac, so the phone cannot connect. Start it; this updates within seconds.",
  );
});

test("the switch turns phone access off", async () => {
  let on = true;
  await pairDialog({ remote_access: () => status({ on }), set_remote_access: (a: { on: boolean }) => status({ on: (on = a.on) }) });
  fireEvent.click(accessSwitch()!);
  await settle();
  expect(calls("set_remote_access")).toEqual([{ on: false }]);
  button("Turn on phone access");
});

test("Make a new token shows the new token", async () => {
  await pairDialog({ remote_access: () => status(), new_remote_token: () => status({ token: "ffffffffffffffffffffffffffffffff" }) });
  fireEvent.click(button("Make a new token"));
  await settle();
  expect(calls("new_remote_token")).toEqual([undefined]);
  screen.getByText("ffffffffffffffffffffffffffffffff");
});

test("phones getting notifications are listed, and Remove takes one off and checks again", async () => {
  let phones = [phone(1, "iPhone (Safari)"), phone(2, "Android (Chrome)")];
  await pairDialog({
    remote_access: () => status(),
    push_phones: () => phones,
    remove_push_phone: (a: { id: number }) => void (phones = phones.filter((p) => p.id !== a.id)),
  });
  const items = screen.getAllByRole("listitem").filter((li) => li.classList.contains("settings-row"));
  expect(items.map((li) => li.querySelector("span")!.textContent)).toEqual([
    `iPhone (Safari), added ${new Date("2026-12-01T12:00:00Z").toLocaleDateString()}`,
    `Android (Chrome), added ${new Date("2026-12-01T12:00:00Z").toLocaleDateString()}`,
  ]);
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
    new_remote_token: () => {
      if (failing) throw "Could not make a token";
      return status();
    },
  });
  phonesFail = true;
  fireEvent.click(button("Make a new token"));
  await settle();
  expect(document.querySelector(".pair > .error")?.textContent).toBe("Could not make a token");
  button("Remove iPhone (Safari)");
  failing = false;
  fireEvent.click(button("Make a new token"));
  await settle();
  expect(document.querySelector(".pair > .error")).toBeNull();
});

test("Pair phone checks again every 5 seconds, and on close stops and gives focus back", async () => {
  const opener = document.createElement("button");
  document.body.append(opener);
  opener.focus();
  const every = vi.spyOn(globalThis, "setInterval");
  const stop = vi.spyOn(globalThis, "clearInterval");
  const { unmount, onClose } = await pairDialog({ remote_access: () => status() });
  expect(calls("remote_access").length).toBe(1);
  const [tick, ms] = every.mock.calls.at(-1)!;
  expect(ms).toBe(5000);
  await act(async () => (tick as () => void)());
  expect(calls("remote_access").length).toBe(2);
  fireEvent.click(button("Close"));
  expect(onClose).toHaveBeenCalledTimes(1);
  opener.blur();
  unmount();
  expect(stop).toHaveBeenCalledWith(every.mock.results.at(-1)!.value);
  expect(document.activeElement).toBe(opener);
  opener.remove();
});

test("a development build says the phone gets the page in dist/; a release build does not", async () => {
  await pairDialog({ remote_access: () => status() });
  screen.getByText(/^This is a development build/);
  cleanup();
  vi.stubEnv("DEV", false);
  await pairDialog({ remote_access: () => status() });
  expect(screen.queryByText(/^This is a development build/)).toBeNull();
});
