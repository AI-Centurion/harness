import { expect, test } from "vitest";
import { DEVICES, OWNER_ME, PEOPLE, makeShared, sharedAnswers } from "./shared";

const request = { device: { id: "nNew", login: "will@x.com", name: "wills-iphone-16", os: "iOS" }, ip: "100.88.14.2", access: "asking" as const, asked_at: "2026-12-01 10:00:00" };

test("a scenario's sharing starts as copies, so changing one leaves the fixtures alone", () => {
  const s = makeShared(OWNER_ME, PEOPLE, DEVICES);
  s.people[0].invited = false;
  s.devices.paired.pop();
  expect(PEOPLE[0].invited).toBe(true);
  expect(DEVICES.paired).toHaveLength(1);
  expect(makeShared(OWNER_ME)).toEqual({ me: OWNER_ME, people: [], devices: { paired: [], requests: [] } });
});

test("invites and their removal change who is invited", () => {
  const s = makeShared(OWNER_ME, PEOPLE);
  const answer = sharedAnswers(s);
  expect(answer.whoami({})).toBe(OWNER_ME);
  answer.invite_people({ people: [{ login: "sam@adeptmind.ai", name: "Sam Reid" }] });
  answer.remove_invite({ login: "daniel@adeptmind.ai" });
  const invited = (answer.tailnet_people({}) as typeof PEOPLE).filter((p) => p.invited).map((p) => p.name);
  expect(invited).toEqual(["Priya Shah", "Sam Reid"]);
});

test("answers to devices and their removal change the owner's devices", () => {
  const s = makeShared(OWNER_ME, [], { ...DEVICES, requests: [request, { ...request, device: { ...request.device, id: "other" } }] });
  const answer = sharedAnswers(s);
  answer.decide_device({ id: "nNew", access: "read" });
  expect(s.devices.requests.map((r) => r.access)).toEqual(["read", "asking"]);
  answer.remove_device({ id: "nPhone" });
  answer.remove_device({ id: "other" });
  expect(answer.device_requests({})).toEqual({ paired: [], requests: [{ ...request, access: "read" }] });
});
