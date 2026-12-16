// Why an item that would start waits while macOS memory pressure is high (queue.rs `MEMORY_SHORT`).
export const MEMORY_SHORT = "Memory is short";

// What an item waits for, from its `waiting` reason: memory, or else a working tree.
export function waitingText(reason: string) {
  return reason === MEMORY_SHORT ? reason : `Waiting for a working tree: ${reason}`;
}
