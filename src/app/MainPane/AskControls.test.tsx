// The row over a project's views: its name, New chat and the Production switch.
import { render, screen } from "@testing-library/react";
import { expect, test, vi } from "vitest";
import { MeContext, OWNER } from "../../sharing";
import { TALK_HINT } from "../../queue";
import { AskControls } from "./AskControls";

const props = { name: "harness", onTalk: vi.fn(), production: false, busy: false, onToggleProduction: vi.fn(), start: null, end: null };

test("New chat's tooltip names the keys that open the New chat dialog", () => {
  render(<AskControls {...props} />);
  expect(screen.getByRole("button", { name: "New chat" }).title).toBe(`${TALK_HINT} (Ctrl+Shift+N)`);
});

test("only a reader sees the Read only chip", () => {
  const { container, rerender } = render(<AskControls {...props} />);
  expect(container.querySelector(".read-only-chip")).toBeNull();
  rerender(
    <MeContext.Provider value={{ ...OWNER, access: "read" }}>
      <AskControls {...props} />
    </MeContext.Provider>,
  );
  expect(container.querySelector(".read-only-chip")!.textContent).toBe("Read only");
});
