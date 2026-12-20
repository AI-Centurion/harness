import { expect, test } from "vitest";
import { Assembler, END, LAST, frames } from "./frames.js";

const bytes = (n) => Uint8Array.from({ length: n }, (_, i) => i % 251);

test("a small message is one frame: stream, flags, header length, header, body, as the Mac reads it", () => {
  const [frame, ...more] = frames(7, { header: { op: "ping" }, body: Uint8Array.of(9) }, false);
  expect(more).toEqual([]);
  const head = new TextEncoder().encode('{"op":"ping"}');
  expect([...frame]).toEqual([0, 0, 0, 7, LAST, 0, 0, 0, head.length, ...head, 9]);
});

test("a message larger than one frame arrives whole, with the stream's end on its last frame only", () => {
  const body = bytes(150_000);
  const parts = frames(3, { header: { op: "get" }, body }, true);
  expect(parts.length).toBe(3);
  expect(parts.map((p) => p[4])).toEqual([0, 0, LAST | END]);
  const assembler = new Assembler();
  expect(assembler.take(parts[0])).toBeNull();
  expect(assembler.take(parts[1])).toBeNull();
  const got = assembler.take(parts[2]);
  expect(got.stream).toBe(3);
  expect(got.end).toBe(true);
  expect(got.message.header).toEqual({ op: "get" });
  expect([...got.message.body]).toEqual([...body]);
});

test("an end with no message is one frame, and streams assemble apart from each other", () => {
  const assembler = new Assembler();
  const [a1, a2] = frames(1, { header: { n: 1 }, body: bytes(70_000) }, false);
  expect(assembler.take(a1)).toBeNull();
  expect(assembler.take(frames(2, null, true)[0])).toEqual({ stream: 2, message: null, end: true });
  expect(assembler.take(a2).message.header).toEqual({ n: 1 });
});
