import { fireEvent, render, screen } from "@testing-library/react";
import { expect, test, vi } from "vitest";
import { HelpTip } from "./HelpTip";

test("the info button targets a bubble with the help, its links and an action that closes it", () => {
  const run = vi.fn();
  render(
    <HelpTip about="Pull requests to show" id="help-text" links={[{ label: "Read more", url: "https://example.com/more" }]} action={{ label: "Reset", run }}>
      Which pull requests the list shows.
    </HelpTip>,
  );
  const button = screen.getByRole("button", { name: "Help: Pull requests to show" });
  const bubble = document.getElementById(button.getAttribute("popovertarget")!)!;
  expect(bubble.className).toBe("help-bubble");
  expect(document.getElementById("help-text")!.textContent).toBe("Which pull requests the list shows.");
  const link = bubble.querySelector("a")!;
  expect([link.textContent, link.getAttribute("href")]).toEqual(["Read more", "https://example.com/more"]);
  const reset = bubble.querySelector("button")!;
  expect(reset.textContent).toBe("Reset");
  expect([reset.getAttribute("popovertarget"), reset.getAttribute("popovertargetaction")]).toEqual([bubble.id, "hide"]);
  fireEvent.click(reset);
  expect(run).toHaveBeenCalledTimes(1);
});

test("without links or an action, the bubble holds only the help", () => {
  render(<HelpTip about="Accounts">Text</HelpTip>);
  const bubble = document.querySelector(".help-bubble")!;
  expect(bubble.children).toHaveLength(1);
  expect(bubble.textContent).toBe("Text");
});
