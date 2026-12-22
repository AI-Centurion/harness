import { expect, test } from "vitest";
import { unseenFrom } from "./unseen";

const at = (...ts: string[]) => ts.map((t) => ({ ts: t, user: "U1", name: "ann", text: "hi", mention: false, files: [], forwarded: [] }));

test("the unseen line starts at the first message after the newest one Claude was given", () => {
  const messages = at("1765900000.000100", "1765900060.000200", "1765900120.000300");
  expect(unseenFrom(messages, null)).toBe(0);
  expect(unseenFrom(messages, "1765900000.000100")).toBe(1);
  expect(unseenFrom(messages, "1765900120.000300")).toBe(3);
  expect(unseenFrom([], "1765900120.000300")).toBe(0);
});
