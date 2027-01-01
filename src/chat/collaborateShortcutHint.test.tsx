import { screen } from "@testing-library/react";
import { expect, test, vi } from "vitest";
import { SharedChat } from "./SharedChat";
import { stub, chat, button, PROJECTS, SLACK_PROJECTS, view, SHOWN } from "./chat.helpers";
import { OWNER_ME } from "../mock/shared";

vi.mock("../app/Sidebar", async (importOriginal) => ({ ...(await importOriginal<typeof import("../app/Sidebar")>()), isMac: true }));

const hint = () => button("Collaborate").querySelector(".shortcut-hint")?.textContent;

test("on a Mac the Collaborate heading shows ⌘⇧C", () => {
  chat(stub());
  expect(hint()).toBe("⌘⇧C");
});

test("the Collaborate heading hides ⌘⇧C when shortcut hints are off", () => {
  view(<SharedChat shared={stub()} projects={PROJECTS} slackProjects={SLACK_PROJECTS} onProject={() => {}} showShortcut={false} />, OWNER_ME, SHOWN);
  expect(screen.getByRole("heading", { name: /Collaborate/ })).toBeTruthy();
  expect(hint()).toBeUndefined();
});
