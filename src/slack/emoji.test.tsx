import { render } from "@testing-library/react";
import { expect, test } from "vitest";
import { emojiFor } from "./emoji";
import { withEmoji } from "./SlackText";

const CUSTOM = { "reindeer-harness": "https://emoji.example/r.png", thumbs: "alias:+1" };

test("a standard name gives its character, a skin tone adds its modifier, and a custom name its image", () => {
  expect(emojiFor("eyes", {})).toEqual({ char: "👀\uFE0F" });
  expect(emojiFor("+1::skin-tone-3", {})).toEqual({ char: "👍🏼" });
  expect(emojiFor("thumbs::skin-tone-6", CUSTOM)).toEqual({ char: "👍🏿" });
  expect(emojiFor("reindeer-harness", CUSTOM)).toEqual({ url: "https://emoji.example/r.png" });
  expect(emojiFor("no-such-emoji", CUSTOM)).toBeNull();
});

test("shortcodes become emoji outside code, and unknown ones stay text", () => {
  const { container } = render(<p>{withEmoji("ok :+1: :nope: `:eyes:` :reindeer-harness:\n```\n:eyes:\n```", CUSTOM)}</p>);
  expect(container.textContent).toBe("ok 👍\uFE0F :nope: `:eyes:` \n```\n:eyes:\n```");
  const img = container.querySelector("img.slack-emoji");
  expect(img?.getAttribute("src")).toBe("https://emoji.example/r.png");
  expect(img?.getAttribute("alt")).toBe(":reindeer-harness:");
});
