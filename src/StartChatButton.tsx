import { useState } from "react";

// A pane's Chat button: starts a conversation in the project with `text`, the thing the pane shows, and stays disabled
// while it starts, so a second click does not start another.
export function StartChatButton({ text, onChat }: { text: string; onChat: (text: string) => Promise<boolean> }) {
  const [starting, setStarting] = useState(false);
  async function start() {
    setStarting(true);
    try {
      await onChat(text);
    } finally {
      setStarting(false);
    }
  }
  return (
    <button disabled={starting} onClick={start}>
      Chat
    </button>
  );
}
