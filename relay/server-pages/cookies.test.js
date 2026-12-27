import { expect, test, vi } from "vitest";
import { CookieJar } from "./cookies.js";

const jar = (now = () => 0) => new CookieJar([], vi.fn(), now);
const answer = (...cookies) => [["content-type", "text/html"], ...cookies.map((c) => ["set-cookie", c])];

test("a cookie of an answer goes into the next request, and is saved", () => {
  const cookies = jar();
  cookies.received(answer("sid=a=b; HttpOnly; Path=/", "theme=dark; Path=/"), "/login");
  expect(cookies.header("/any?q=1")).toBe("sid=a=b; theme=dark");
  expect(cookies.save).toHaveBeenCalledOnce();
});

test("an answer without cookies saves nothing", () => {
  const cookies = jar();
  cookies.received(answer(), "/");
  expect(cookies.save).not.toHaveBeenCalled();
});

test("a page neither sees nor changes a cookie kept from scripts", () => {
  const cookies = jar();
  cookies.received(answer("sid=secret; HttpOnly; Path=/"), "/");
  cookies.setByPage("sid=stolen; path=/", "/");
  cookies.setByPage("other=1; HttpOnly", "/");
  cookies.setByPage("own=2", "/");
  expect(cookies.visible("/")).toBe("own=2");
  expect(cookies.header("/")).toBe("sid=secret; own=2");
});

test("a cookie goes only to paths under its own, the most specific first", () => {
  const cookies = jar();
  cookies.received(answer("all=1; Path=/", "admin=1"), "/admin/login");
  expect(cookies.header("/admin/users")).toBe("admin=1; all=1");
  expect(cookies.header("/admin")).toBe("admin=1; all=1");
  expect(cookies.header("/administrators")).toBe("all=1");
});

test("a cookie runs out at its Max-Age or Expires, and one already out removes it", () => {
  let now = 0;
  const cookies = jar(() => now);
  cookies.received(answer("short=1; Max-Age=10", "long=1; Expires=Thu, 01 Jan 1970 00:01:00 GMT", "gone=1"), "/");
  cookies.received(answer("gone=; Max-Age=0"), "/");
  expect(cookies.header("/")).toBe("short=1; long=1");
  now = 10_000;
  expect(cookies.header("/")).toBe("long=1");
  now = 60_000;
  expect(cookies.header("/")).toBe("");
});
