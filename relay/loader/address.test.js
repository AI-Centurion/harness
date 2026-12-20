import { expect, test } from "vitest";
import { deviceName, link, pasted, room } from "./address.js";

const ROOM = "A".repeat(43);
const OTHER = "B".repeat(43);
const KEY = "C".repeat(43);
const ORIGIN = "https://relay.ai-centurion.io";

test("the room is the 43 characters in /m/<room>/, and nothing else is one", () => {
  expect(room(`/m/${ROOM}/`)).toBe(ROOM);
  expect(room(`/m/${ROOM}`)).toBeNull();
  expect(room("/m/short/")).toBeNull();
});

test("a pairing, invite or build link gives its kind, its code and the Mac's key as 32 bytes", () => {
  const pair = link(`#pair=abc.${KEY}`);
  expect([pair.kind, pair.code, pair.mac.length]).toEqual(["pair", "abc", 32]);
  expect(link(`#invite=1-x.${KEY}`).kind).toBe("invite");
  expect(link(`#key=k_1.${KEY}`).kind).toBe("key");
  expect(link(`#other=abc.${KEY}`)).toBeNull();
  expect(link("")).toBeNull();
});

test("a pasted link to this room gives the link, one to another room the address to open, anything else null", () => {
  expect(pasted(`  ${ORIGIN}/m/${ROOM}/#pair=abc.${KEY}\n`, ROOM, ORIGIN).link.code).toBe("abc");
  expect(pasted(`${ORIGIN}/m/${OTHER}/#invite=abc.${KEY}`, ROOM, ORIGIN)).toEqual({ go: `${ORIGIN}/m/${OTHER}/#invite=abc.${KEY}` });
  expect(pasted(`https://evil.example/m/${ROOM}/#pair=abc.${KEY}`, ROOM, ORIGIN)).toBeNull();
  expect(pasted(`${ORIGIN}/m/${ROOM}/`, ROOM, ORIGIN)).toBeNull();
  expect(pasted("not a link", ROOM, ORIGIN)).toBeNull();
});

test("a device is named after the kind the browser says it runs on", () => {
  expect(deviceName("Mozilla/5.0 (iPhone; CPU iPhone OS 18_0 like Mac OS X)")).toBe("iPhone");
  expect(deviceName("Mozilla/5.0 (iPad; CPU OS 18_0 like Mac OS X)")).toBe("iPad");
  expect(deviceName("Mozilla/5.0 (Linux; Android 15)")).toBe("Android phone");
  expect(deviceName("Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7)")).toBe("Mac browser");
  expect(deviceName("curl/8")).toBe("Browser");
});
