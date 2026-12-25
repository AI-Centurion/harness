import { invoke } from "@tauri-apps/api/core";
import { vi } from "vitest";

// The arguments of each call to the command `cmd`.
export const calls = (cmd: string) => vi.mocked(invoke).mock.calls.filter(([c]) => c === cmd).map(([, a]) => a);
