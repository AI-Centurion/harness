import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, expect, test, vi } from "vitest";
import { type SettingsPage, SettingsPageList } from "./SettingsPageList";

afterEach(cleanup);

const PAGES: SettingsPage[] = [
  { name: "General", icon: "sliders", content: null },
  { name: "Remote work", icon: "relay", content: null },
  { name: "Slack", icon: "hash", state: "Signed in", content: null },
];

function show(phone: boolean) {
  const openPage = vi.fn();
  render(<SettingsPageList pages={PAGES} open="General" openPage={openPage} id="settings" phone={phone} />);
  screen.getByRole("tab", { name: "General" }).focus();
  const press = (key: string) => {
    fireEvent.keyDown(document.activeElement!, { key });
    return document.activeElement!.textContent;
  };
  return { openPage, press };
}

test("the arrow keys, Home and End open the page they reach, going round at the ends", () => {
  const { openPage, press } = show(false);
  expect(["ArrowDown", "End", "ArrowDown", "ArrowUp", "Home", "a"].map(press)).toEqual(["Remote work", "Slack", "General", "Slack", "General", "General"]);
  expect(openPage.mock.calls.flat()).toEqual(["Remote work", "Slack", "General", "Slack", "General"]);
});

test("on the phone the arrow keys only move along the list, which shows each page's state", () => {
  const { openPage, press } = show(true);
  expect(press("End")).toBe("SlackSigned in");
  expect(openPage).not.toHaveBeenCalled();
});
