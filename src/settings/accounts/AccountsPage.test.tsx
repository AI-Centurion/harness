// Settings → Accounts (AccountsPage): the saved Claude and DeepSeek accounts, and the form that adds one.
import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import { invoke } from "@tauri-apps/api/core";
import { beforeEach, expect, test, vi } from "vitest";
import { AccountsPage } from "./AccountsPage";
import { ACCOUNTS } from "../../mock/fixtures";

const calls = (cmd: string) => vi.mocked(invoke).mock.calls.filter(([c]) => c === cmd).map(([, a]) => a);

beforeEach(() => {
  vi.mocked(invoke).mockImplementation((async (cmd: string) => {
    if (cmd === "list_claude_accounts") return ACCOUNTS;
    if (cmd === "list_paused_claude_accounts") return ["work"];
    if (cmd === "list_claude_account_thresholds") return { "@main": 95, work: 80 };
    if (cmd === "get_settings") return { automatic: true };
    return null;
  }) as typeof invoke);
});

const threshold = (label: string) => screen.getByRole("spinbutton", { name: `Switch threshold of ${label}, in percent` }) as HTMLInputElement;

test("the main login and each Claude account show their switch threshold; a DeepSeek account has none", async () => {
  render(<AccountsPage showCount={() => {}} />);
  await waitFor(() => expect(threshold("work").value).toBe("80"));
  expect(threshold("Main login").value).toBe("95");
  expect(screen.queryByRole("spinbutton", { name: /deepseek/ })).toBeNull();
});

test("a switch threshold is saved on blur and on Enter, kept to 1 to 100", async () => {
  render(<AccountsPage showCount={() => {}} />);
  await waitFor(() => expect(threshold("work").value).toBe("80"));
  fireEvent.change(threshold("work"), { target: { value: "90" } });
  fireEvent.blur(threshold("work"));
  await waitFor(() => expect(calls("set_claude_account_threshold")).toEqual([{ name: "work", percent: 90 }]));
  await waitFor(() => expect(threshold("Main login").disabled).toBe(false));
  const main = threshold("Main login");
  main.focus();
  fireEvent.change(main, { target: { value: "150" } });
  fireEvent.keyDown(main, { key: "Enter" });
  await waitFor(() => expect(calls("set_claude_account_threshold")).toHaveLength(2));
  expect(calls("set_claude_account_threshold")[1]).toEqual({ name: "@main", percent: 100 });
  expect(main.value).toBe("100");
});

test("an unchanged, empty or non-number threshold is not saved and shows the saved value again", async () => {
  render(<AccountsPage showCount={() => {}} />);
  await waitFor(() => expect(threshold("work").value).toBe("80"));
  const work = threshold("work");
  fireEvent.keyDown(work, { key: "Tab" });
  fireEvent.blur(work);
  fireEvent.change(work, { target: { value: "" } });
  fireEvent.blur(work);
  expect(work.value).toBe("80");
  fireEvent.change(work, { target: { value: "1e" } });
  fireEvent.blur(work);
  expect(work.value).toBe("80");
  expect(calls("set_claude_account_threshold")).toEqual([]);
});

test("before the thresholds are listed, each account shows the default of 95", async () => {
  vi.mocked(invoke).mockImplementation((async (cmd: string) => {
    if (cmd === "list_claude_accounts") return ACCOUNTS;
    if (cmd === "list_claude_account_thresholds") return new Promise(() => {});
    return [];
  }) as typeof invoke);
  render(<AccountsPage showCount={() => {}} />);
  expect(threshold("Main login").value).toBe("95");
});

test("a DeepSeek account is marked DeepSeek and pauses like a Claude account", async () => {
  render(<AccountsPage showCount={() => {}} />);
  await screen.findByText("deepseek");
  expect(screen.getByText("DeepSeek")).toBeTruthy();
  fireEvent.click(screen.getByRole("button", { name: "Pause deepseek" }));
  await waitFor(() => expect(calls("set_claude_account_paused")).toEqual([{ name: "deepseek", paused: true }]));
});

test("removing a DeepSeek account asks about its API key, a Claude account about its token", async () => {
  render(<AccountsPage showCount={() => {}} />);
  fireEvent.click(await screen.findByRole("button", { name: "Remove deepseek" }));
  expect(screen.getByText("Remove deepseek and delete its API key from the Keychain?")).toBeTruthy();
  fireEvent.click(screen.getByRole("button", { name: "Cancel" }));
  fireEvent.click(screen.getByRole("button", { name: "Remove work" }));
  expect(screen.getByText("Remove work and delete its token from the Keychain?")).toBeTruthy();
});

test("the form adds a Claude account with a token by default", async () => {
  render(<AccountsPage showCount={() => {}} />);
  await screen.findByText("deepseek");
  fireEvent.click(screen.getByRole("button", { name: "Add account" }));
  expect(screen.queryByText(/Runs on DeepSeek's models/)).toBeNull();
  fireEvent.change(screen.getByRole("textbox", { name: "Name" }), { target: { value: "home" } });
  (screen.getByLabelText("Token") as HTMLInputElement).value = "tok";
  fireEvent.click(screen.getByRole("button", { name: "Save account" }));
  await waitFor(() => expect(calls("add_claude_account")).toEqual([{ name: "home", kind: "claude", token: "tok" }]));
});

test("choosing DeepSeek asks for an API key, says what the account is for, and sends the kind", async () => {
  render(<AccountsPage showCount={() => {}} />);
  await screen.findByText("deepseek");
  fireEvent.click(screen.getByRole("button", { name: "Add account" }));
  fireEvent.change(screen.getByRole("combobox", { name: "Kind" }), { target: { value: "deepseek" } });
  expect(screen.getByText("Runs on DeepSeek's models. Its main model can't read images, so image attachments are turned off in sessions on it.")).toBeTruthy();
  expect(screen.queryByLabelText("Token")).toBeNull();
  fireEvent.change(screen.getByRole("textbox", { name: "Name" }), { target: { value: "ds2" } });
  const key = screen.getByLabelText("API key") as HTMLInputElement;
  key.value = "sk-key";
  fireEvent.click(screen.getByRole("button", { name: "Save account" }));
  await waitFor(() => expect(calls("add_claude_account")).toEqual([{ name: "ds2", kind: "deepseek", token: "sk-key" }]));
  // Added, the form closes.
  await waitFor(() => expect(screen.queryByLabelText("API key")).toBeNull());
});

test("Automatic turns on and off from its switch", async () => {
  render(<AccountsPage showCount={() => {}} />);
  const box = (await screen.findByRole("switch", { name: "Switch accounts automatically" })) as HTMLInputElement;
  await waitFor(() => expect(box.disabled).toBe(false));
  fireEvent.click(box);
  await waitFor(() => expect(box.checked).toBe(false));
  expect(calls("set_automatic")).toEqual([{ on: false }]);
});

test("Trim prompts shows the saved switch and turns on and off from its switch", async () => {
  vi.mocked(invoke).mockImplementation((async (cmd: string) => {
    if (cmd === "get_settings") return { automatic: true, trim_prompts: false };
    return cmd.startsWith("list_") ? [] : null;
  }) as typeof invoke);
  render(<AccountsPage showCount={() => {}} />);
  const box = (await screen.findByRole("switch", { name: "Trim prompts" })) as HTMLInputElement;
  await waitFor(() => expect(box.disabled).toBe(false));
  expect(box.checked).toBe(false);
  expect(screen.getByText(/DeepSeek accounts are never trimmed/)).toBeTruthy();
  fireEvent.click(box);
  await waitFor(() => expect(box.checked).toBe(true));
  expect(calls("set_trim_prompts")).toEqual([{ on: true }]);
});

test("Trim prompts cannot be changed until the settings load", async () => {
  vi.mocked(invoke).mockImplementation((async (cmd: string) => {
    if (cmd === "get_settings") return new Promise(() => {});
    return cmd.startsWith("list_") ? [] : null;
  }) as typeof invoke);
  render(<AccountsPage showCount={() => {}} />);
  const box = (await screen.findByRole("switch", { name: "Trim prompts" })) as HTMLInputElement;
  expect(box.disabled).toBe(true);
  expect(box.checked).toBe(true);
});

test("Remove deletes the account, and the pause button pauses or resumes a Claude account", async () => {
  vi.mocked(invoke).mockImplementation((async (cmd: string) => {
    if (cmd === "list_claude_accounts") return [...ACCOUNTS, { name: "home", kind: "claude" }];
    if (cmd === "list_paused_claude_accounts") return ["work"];
    if (cmd === "list_claude_account_thresholds") return {};
    if (cmd === "get_settings") return { automatic: true };
    return null;
  }) as typeof invoke);
  render(<AccountsPage showCount={() => {}} />);
  fireEvent.click(await screen.findByRole("button", { name: "Pause home" }));
  await waitFor(() => expect(calls("set_claude_account_paused")).toEqual([{ name: "home", paused: true }]));
  await waitFor(() => expect((screen.getByRole("button", { name: "Resume work" }) as HTMLButtonElement).disabled).toBe(false));
  fireEvent.click(screen.getByRole("button", { name: "Resume work" }));
  await waitFor(() => expect(calls("set_claude_account_paused")).toHaveLength(2));
  expect(calls("set_claude_account_paused")[1]).toEqual({ name: "work", paused: false });
  fireEvent.click(screen.getByRole("button", { name: "Remove deepseek" }));
  fireEvent.click(screen.getByRole("button", { name: "Remove" }));
  await waitFor(() => expect(calls("remove_claude_account")).toEqual([{ name: "deepseek" }]));
});

test("a refused add and a list that cannot be read show their errors", async () => {
  vi.mocked(invoke).mockImplementation((async (cmd: string) => {
    if (cmd === "list_claude_accounts") throw "The list could not be read.";
    if (cmd === "add_claude_account") throw "Paste the API key.";
    if (cmd === "get_settings") throw "No settings.";
    return [];
  }) as typeof invoke);
  render(<AccountsPage showCount={() => {}} />);
  expect(await screen.findByText(/The list could not be read\.|No settings\./)).toBeTruthy();
  fireEvent.click(screen.getByRole("button", { name: "Add account" }));
  fireEvent.change(screen.getByRole("textbox", { name: "Name" }), { target: { value: "ds" } });
  fireEvent.click(screen.getByRole("button", { name: "Save account" }));
  expect(await screen.findByText("Paste the API key.")).toBeTruthy();
});

test("the count of accounts, with the main login, is passed on", async () => {
  const showCount = vi.fn();
  render(<AccountsPage showCount={showCount} />);
  await waitFor(() => expect(showCount).toHaveBeenLastCalledWith(ACCOUNTS.length + 1));
});
