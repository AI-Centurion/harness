// What someone invited to read Harness sees: the banner, the chip and the note in place of the message box.
import { render, screen } from "@testing-library/react";
import { expect, test } from "vitest";
import { ReadOnlyBanner, ReadOnlyChip, ReadOnlyNote } from "./readonly";
import { LogView } from "./log";
import { MeContext, type Whoami } from "./sharing";
import { GUEST_ME } from "./mock/shared";

globalThis.ResizeObserver ??= class {
  observe() {}
  unobserve() {}
  disconnect() {}
} as unknown as typeof ResizeObserver;

test("the banner names the owner and the Mac, and its short form only the owner", () => {
  render(<ReadOnlyBanner me={GUEST_ME} />);
  const banner = screen.getByRole("status");
  expect(banner.querySelector(".read-only-long")!.textContent).toBe("You're viewing Will's Harness on wills-mbp. Nothing you click here changes it.");
  expect(banner.querySelector(".read-only-short")!.textContent).toBe("Will's Harness");
});

test("with no owner or Mac named yet, the banner says the owner's Harness", () => {
  render(<ReadOnlyBanner me={{ ...GUEST_ME, owner: "", mac: "" }} />);
  expect(screen.getByRole("status").querySelector(".read-only-long")!.textContent).toBe("You're viewing the owner's Harness. Nothing you click here changes it.");
});

test("the chip says Read only", () => {
  render(<ReadOnlyChip />);
  expect(screen.getByText("Read only").className).toBe("read-only-chip");
});

test("the note names the owner from the window's whoami", () => {
  render(
    <MeContext.Provider value={GUEST_ME}>
      <ReadOnlyNote />
    </MeContext.Provider>,
  );
  expect(screen.getByText(/^Read only\./).textContent).toBe("Read only. Only Will can message Claude here. Talk to Will in the chat.");
});

const agentPage = (me?: Whoami) => {
  const page = <LogView sessionId="s1" transcript="s1" agent={{ name: "Fix it", working: false, pane: "json:fix-it", persona: "dev", model: "claude-opus-4", tokens: null, contextWindow: null }} />;
  return render(me ? <MeContext.Provider value={me}>{page}</MeContext.Provider> : page);
};

test("for read access an agent's page shows the note and no message box", () => {
  agentPage(GUEST_ME);
  expect(screen.queryByRole("textbox", { name: "Message to Fix it" })).toBeNull();
  expect(screen.getByText(/Only Will can message Claude here/)).toBeTruthy();
  expect(screen.queryByRole("combobox", { name: "Model" })).toBeNull();
  expect(screen.getByText("opus-4")).toBeTruthy();
});

test("for the owner an agent's page keeps its message box", () => {
  agentPage();
  expect(screen.getByRole("textbox", { name: "Message to Fix it" })).toBeTruthy();
  expect(screen.queryByText(/can message Claude here/)).toBeNull();
});
