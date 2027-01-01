import { act, fireEvent, render, screen } from "@testing-library/react";
import { invoke } from "@tauri-apps/api/core";
import { expect, test, vi } from "vitest";
import { ModelMenu, modelFamily } from "./ModelMenu";

const settle = () => act(async () => {});
const menu = () => screen.getByRole("combobox", { name: "Model" }) as HTMLSelectElement;
const shown = () => [menu().value, menu().selectedOptions[0].textContent];
const background = { pane: "json:fix-it", onGitHub: false, accountKind: "claude" as const };

test("a full model id belongs to its family, and an alias to itself", () => {
  expect([modelFamily("claude-opus-4-1"), modelFamily("claude-3-5-haiku-20241022"), modelFamily("sonnet"), modelFamily("deepseek-chat")]).toEqual(["opus", "haiku", "sonnet", null]);
});

test("a pick shows at once, switches the agent, and stays until the agent's model changes", async () => {
  vi.mocked(invoke).mockResolvedValue(undefined);
  const { rerender } = render(<ModelMenu model="claude-opus-4-1" agent={background} onError={vi.fn()} />);
  expect(shown()).toEqual(["opus", "opus-4-1"]);
  expect([...menu().options].map((o) => o.textContent)).toEqual(["fable", "opus-4-1", "sonnet", "haiku"]);
  expect(menu().disabled).toBe(false);
  fireEvent.change(menu(), { target: { value: "sonnet" } });
  expect(shown()).toEqual(["sonnet", "sonnet"]);
  await settle();
  expect(vi.mocked(invoke)).toHaveBeenCalledWith("set_agent_model", { pane: "json:fix-it", model: "sonnet" });
  rerender(<ModelMenu model="claude-sonnet-4-5" agent={background} onError={vi.fn()} />);
  expect(shown()).toEqual(["sonnet", "sonnet-4-5"]);
});

test("a switch that fails goes back to the model before it and says why", async () => {
  vi.mocked(invoke).mockRejectedValue("This agent runs on DeepSeek, which has one model.");
  const onError = vi.fn();
  render(<ModelMenu model="opus" agent={background} onError={onError} />);
  fireEvent.change(menu(), { target: { value: "haiku" } });
  await settle();
  expect(shown()).toEqual(["opus", "opus"]);
  expect(onError).toHaveBeenCalledWith("Model not changed: This agent runs on DeepSeek, which has one model.");
});

test.each([
  [{ ...background, accountKind: "deepseek" as const }, "It runs on DeepSeek, which has one model."],
  [{ ...background, onGitHub: true }, "It runs on GitHub, which keeps its model until its next start."],
  [{ ...background, pane: "%7" }, "In its terminal, type /model."],
  [{ ...background, pane: null }, "This agent has ended."],
])("the menu is off, with the reason as its title, for %o", (agent, reason) => {
  render(<ModelMenu model="opus" agent={agent} onError={vi.fn()} />);
  expect([menu().disabled, menu().title]).toEqual([true, reason]);
});

test("an agent with no model shows a menu only while it can switch", () => {
  const { rerender } = render(<ModelMenu model={null} agent={background} onError={vi.fn()} />);
  expect(shown()).toEqual(["", "Model"]);
  rerender(<ModelMenu model={null} agent={{ ...background, pane: null }} onError={vi.fn()} />);
  expect(screen.queryByRole("combobox")).toBeNull();
});

test("DeepSeek's reason comes first, as /model in its terminal would not help either", () => {
  render(<ModelMenu model="opus" agent={{ ...background, pane: "%7", accountKind: "deepseek" }} onError={vi.fn()} />);
  expect(menu().title).toBe("It runs on DeepSeek, which has one model.");
});

test("a model outside MODELS keeps its own name as the first option", () => {
  render(<ModelMenu model="claude-deepseek-chat" agent={background} onError={vi.fn()} />);
  expect(shown()).toEqual(["", "deepseek-chat"]);
});
