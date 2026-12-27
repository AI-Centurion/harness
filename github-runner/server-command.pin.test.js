import { describe, expect, it } from "vitest";
import { parse } from "./server-command.js";

const USAGE = 'Usage: harness-command server [--user-facing] [--wait] <name> <url> "<command>" | server stop <name>';

describe("the arguments of harness-command server on a runner", () => {
  it("stops a server by name", () => {
    expect(parse(["stop", "web"])).toEqual({ stop: "web" });
  });

  it("starts a server, with its flags anywhere", () => {
    expect(parse(["web", "http://localhost:1", "npm run dev"])).toEqual({ name: "web", url: "http://localhost:1", command: "npm run dev", userFacing: false, wait: false });
    expect(parse(["--wait", "web", "--user-facing", "http://localhost:1", "npm run dev"])).toEqual({ name: "web", url: "http://localhost:1", command: "npm run dev", userFacing: true, wait: true });
    expect(parse(["web", "http://localhost:1", "npm run dev", "--user-facing"])).toMatchObject({ userFacing: true, wait: false });
    expect(parse(["--wait", "web", "http://localhost:1", "x"])).toMatchObject({ userFacing: false, wait: true });
  });

  it("takes a server called stop as any other", () => {
    expect(parse(["stop", "http://localhost:1", "npm start"])).toEqual({ name: "stop", url: "http://localhost:1", command: "npm start", userFacing: false, wait: false });
    expect(() => parse(["stop"])).toThrow(new Error(USAGE));
    expect(() => parse(["--wait", "web"])).toThrow(new Error(USAGE));
  });

  it("shows how to use it when an argument is missing or extra", () => {
    expect(() => parse([])).toThrow(new Error(USAGE));
    expect(() => parse(["web", "http://localhost:1"])).toThrow(new Error(USAGE));
    expect(() => parse(["web", "http://localhost:1", "npm", "run"])).toThrow(new Error(USAGE));
  });

  it("refuses a database, which a runner cannot keep", () => {
    expect(() => parse(["--database", "web", "http://localhost:1", "x"])).toThrow(new Error("--database is not available on a GitHub runner: the runner and its databases are deleted when the task ends."));
  });
});
