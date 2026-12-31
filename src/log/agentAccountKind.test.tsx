import { act, renderHook } from "@testing-library/react";
import { invoke } from "@tauri-apps/api/core";
import { expect, test, vi } from "vitest";
import { useAgentAccountKind } from "./agentAccountKind";

test("an answer for a pane the agent has left is ignored", async () => {
  let answerFirst: (kind: string) => void = () => {};
  vi.mocked(invoke).mockImplementation(async (_cmd, args) => ((args as { pane: string }).pane === "%1" ? new Promise((resolve) => (answerFirst = resolve)) : "claude"));
  const { result, rerender } = renderHook(({ pane }) => useAgentAccountKind(pane), { initialProps: { pane: "%1" } });
  rerender({ pane: "%2" });
  await act(async () => answerFirst("deepseek"));
  expect(result.current).toBe("claude");
});
