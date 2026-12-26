import { expect, test } from "vitest";
import { pageAnswer } from "./answers.js";

const bytes = (text) => new TextEncoder().encode(text);
const text = (bytes) => new TextDecoder().decode(bytes);
const page = (...headers) => ({ status: 200, headers: [["content-type", "text/html; charset=utf-8"], ...headers] });

test("a page gets the script first after its doctype, once", () => {
  const { body } = pageAnswer(page(), true);
  expect(text(body(bytes("<!-- a --><!DOCTYPE html><html>é")))).toBe('<!-- a --><!DOCTYPE html><script src="/__harness/pages/page.js"></script><html>é');
  expect(text(body(bytes("<p>more")))).toBe("<p>more");
});

test("a page with no doctype gets the script at its start", () => {
  expect(text(pageAnswer(page(), true).body(bytes("<p>hi")))).toBe('<script src="/__harness/pages/page.js"></script><p>hi');
});

test("the script carries the nonce the page's policy asks for", () => {
  const { body } = pageAnswer(page(["content-security-policy", "script-src 'nonce-a1+/='"]), true);
  expect(text(body(bytes("<p>")))).toContain('nonce="a1+/="');
});

test("what is not a page the browser goes to stays as it was", () => {
  const image = { status: 200, headers: [["content-type", "image/png"], ["content-length", "3"]] };
  expect(pageAnswer(image, true).head).toEqual(image);
  expect(text(pageAnswer(page(), false).body(bytes("<p>")))).toBe("<p>");
});

test("the headers that would stop the frame or show a cookie are left out", () => {
  const { head } = pageAnswer(page(["x-frame-options", "DENY"], ["set-cookie", "sid=1"], ["content-length", "9"], ["content-security-policy", "default-src 'self'; frame-ancestors 'none'"]), true);
  expect(head.headers).toEqual([["content-type", "text/html; charset=utf-8"], ["content-security-policy", "default-src 'self'"]]);
});
