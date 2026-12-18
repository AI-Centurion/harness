import { fireEvent, render, screen } from "@testing-library/react";
import { expect, test } from "vitest";
import { backend, calls } from "../chat/chat.helpers";
import { pieces, SlackText } from "./SlackText";

test("an address is cut from the text without the punctuation and quotes around it", () => {
  expect(pieces("the thread - “https://a.slack.com/archives/C1/p17”\nthanks")).toEqual([
    { text: "the thread - “" },
    { text: "https://a.slack.com/archives/C1/p17", url: "https://a.slack.com/archives/C1/p17" },
    { text: "”\nthanks" },
  ]);
  expect(pieces("see (http://x.dev/a?b=1). Or https://")).toEqual([{ text: "see (" }, { text: "http://x.dev/a?b=1", url: "http://x.dev/a?b=1" }, { text: "). Or https://" }]);
  expect(pieces("no links")).toEqual([{ text: "no links" }]);
});

test("a link opens in the browser and the rest stays text", () => {
  backend({ open_url: () => undefined });
  const { container } = render(<SlackText text={'<b>hi</b> see the doc (https://x.dev/a)'} />);
  expect(container.querySelector("b")).toBeNull();
  expect(container.textContent).toBe("<b>hi</b> see the doc (https://x.dev/a)");
  fireEvent.click(screen.getByRole("link", { name: "https://x.dev/a" }));
  expect(calls("open_url")).toEqual([["open_url", { url: "https://x.dev/a" }]]);
});
