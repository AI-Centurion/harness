// The main login's token for GitHub: getting one on the setup page (Setup.tsx) and in Settings → Remote work.
import { act, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { invoke } from "@tauri-apps/api/core";
import { useState } from "react";
import { beforeEach, expect, test, vi } from "vitest";
import { MainTokenRow } from "./remoteWork/MainTokenRow";
import { Setup } from "./Setup";
import type { MainTokenProgress } from "./useMainTokenCreation";

const calls = (cmd: string) => vi.mocked(invoke).mock.calls.filter(([c]) => c === cmd).map(([, a]) => a as Record<string, unknown>);
let answers: Record<string, () => unknown>;
beforeEach(() => {
  answers = { main_claude_token_saved: () => false };
  vi.mocked(invoke).mockImplementation((async (cmd: string) => answers[cmd]?.() ?? null) as typeof invoke);
});
const refuse = (reason: string) => () => {
  throw reason;
};

const ALL_FOUND = { items: [{ name: "claude", found: true }], restart: false, backup: true };
const button = (name: string) => screen.getByRole("button", { name });
const paste = (value: string) => fireEvent.change(screen.getByLabelText("Main login's token"), { target: { value } });
const runs = () => calls("create_main_claude_token").map((a) => a.run);
// Tells the page of the last attempt started how it goes, as the Mac does.
const tell = (progress: MainTokenProgress) => act(() => (calls("create_main_claude_token").at(-1)!.onProgress as { onmessage: (p: MainTokenProgress) => void }).onmessage(progress));

// The row as the GitHub runners card holds it.
function Row() {
  const [saved, setSaved] = useState<boolean | null>(false);
  return <MainTokenRow saved={saved} setSaved={setSaved} />;
}
const openForm = () => fireEvent.click(button("Create the main login's token"));

test("Settings creates the token while the user approves in the browser, then offers to replace it", async () => {
  render(<Row />);
  expect(screen.getByText("None")).toBeTruthy();
  openForm();
  expect(screen.getByRole("status").textContent).toContain("Approve access in your browser");
  expect(runs()).toHaveLength(1);
  expect(screen.queryByRole("button", { name: "Open the sign-in page" })).toBeNull();
  expect(screen.getByRole("status").textContent).not.toContain("If no browser opened");
  tell({ state: "saved" });
  expect(await screen.findByText("Saved")).toBeTruthy();
  expect(button("Replace the main login's token")).toBeTruthy();
  await waitFor(() => expect(calls("cancel_main_claude_token")).toEqual([{ run: runs()[0] }]));
});

test("the sign-in link opens on request and the code reaches the Mac", async () => {
  render(<Row />);
  openForm();
  tell({ state: "waiting", signInLink: "https://claude.ai/oauth/authorize?x=1", codeAsked: true });
  expect(screen.getByRole("status").textContent).toContain("If no browser opened, open the sign-in page.");
  const codeField = screen.getByLabelText("Sign-in code");
  expect(codeField.getAttribute("spellcheck")).toBe("false");
  expect(document.querySelector(".main-token .error")).toBeNull();
  fireEvent.click(button("Open the sign-in page"));
  expect(calls("open_url")).toEqual([{ url: "https://claude.ai/oauth/authorize?x=1" }]);
  fireEvent.change(screen.getByLabelText("Sign-in code"), { target: { value: "abc-123" } });
  fireEvent.click(button("Send code"));
  await waitFor(() => expect(calls("send_main_claude_token_code")).toEqual([{ run: runs()[0], code: "abc-123" }]));
});

test("a refused code says why", async () => {
  answers.send_main_claude_token_code = refuse("Paste the code the sign-in page shows.");
  render(<Row />);
  openForm();
  tell({ state: "waiting", signInLink: null, codeAsked: true });
  fireEvent.click(button("Send code"));
  expect(await screen.findByText("Paste the code the sign-in page shows.")).toBeTruthy();
});

test("a failure says why and Try again starts a new attempt after ending the first", async () => {
  render(<Row />);
  openForm();
  tell({ state: "failed", reason: "`claude setup-token` ended without printing a token." });
  expect(screen.getByText("`claude setup-token` ended without printing a token.")).toBeTruthy();
  fireEvent.click(button("Try again"));
  expect(runs()).toHaveLength(2);
  expect(runs()[1]).not.toBe(runs()[0]);
  await waitFor(() => expect(calls("cancel_main_claude_token")).toEqual([{ run: runs()[0] }]));
  expect(screen.queryByRole("button", { name: "Try again" })).toBeNull();
  const first = calls("create_main_claude_token")[0].onProgress as { onmessage: (p: MainTokenProgress) => void };
  act(() => first.onmessage({ state: "failed", reason: "from the ended attempt" }));
  expect(screen.queryByText("from the ended attempt")).toBeNull();
});

test("a Mac that cannot start claude setup-token says why", async () => {
  answers.create_main_claude_token = refuse("Claude Code is not installed yet.");
  render(<Row />);
  openForm();
  expect(await screen.findByText("Claude Code is not installed yet.")).toBeTruthy();
  expect(button("Try again")).toBeTruthy();
});

test("Cancel closes the form and ends claude setup-token", async () => {
  render(<Row />);
  openForm();
  fireEvent.click(button("Cancel"));
  expect(screen.queryByRole("status")).toBeNull();
  expect(screen.getByText("None")).toBeTruthy();
  await waitFor(() => expect(calls("cancel_main_claude_token")).toEqual([{ run: runs()[0] }]));
});

test("a token pasted by hand is saved without its line breaks, and a refused one says why", async () => {
  answers.save_main_claude_token = refuse("Paste the token.");
  render(<Row />);
  openForm();
  fireEvent.click(screen.getByText("Paste a token instead"));
  expect(screen.getByLabelText("Main login's token").getAttribute("spellcheck")).toBe("false");
  expect(document.querySelector(".pasted-token .error")).toBeNull();
  fireEvent.click(button("Save token"));
  expect(await screen.findByText("Paste the token.")).toBeTruthy();
  answers.save_main_claude_token = () => null;
  paste("  sk-ant-oat01-abc def ");
  fireEvent.click(button("Save token"));
  expect(await screen.findByText("Saved")).toBeTruthy();
  expect(calls("save_main_claude_token").at(-1)).toEqual({ token: "sk-ant-oat01-abcdef" });
});

test("Save token is disabled while the token is being saved", async () => {
  answers.save_main_claude_token = () => new Promise(() => {});
  render(<Row />);
  openForm();
  fireEvent.click(button("Save token"));
  await waitFor(() => expect((button("Save token") as HTMLButtonElement).disabled).toBe(true));
});

test("setup's last step gets the token, or is skipped", async () => {
  const onDone = vi.fn();
  render(<Setup check={ALL_FOUND} onDone={onDone} />);
  expect(await screen.findByRole("heading", { name: "Create a token for GitHub" })).toBeTruthy();
  await waitFor(() => expect(runs()).toHaveLength(1));
  tell({ state: "saved" });
  await waitFor(() => expect(onDone).toHaveBeenCalledTimes(1));
  fireEvent.click(button("Skip"));
  expect(onDone).toHaveBeenCalledTimes(2);
});

test("setup passes over the token step when one is saved, and shows it when the Keychain does not answer", async () => {
  const onDone = vi.fn();
  answers.main_claude_token_saved = () => true;
  const page = render(<Setup check={ALL_FOUND} onDone={onDone} />);
  await waitFor(() => expect(onDone).toHaveBeenCalledTimes(1));
  expect(screen.queryByRole("heading")).toBeNull();
  expect(runs()).toEqual([]);
  page.unmount();
  answers.main_claude_token_saved = refuse("locked");
  render(<Setup check={ALL_FOUND} onDone={onDone} />);
  expect(await screen.findByRole("button", { name: "Skip" })).toBeTruthy();
});
