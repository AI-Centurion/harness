import { useState } from "react";

const OPEN_KEY = "chatOpen";

// Whether the chat under the queue is open (kept in localStorage, open until minimised).
export function useChatOpen() {
  const [open, setOpen] = useState(() => localStorage.getItem(OPEN_KEY) !== "0");
  const toggle = () => {
    localStorage.setItem(OPEN_KEY, open ? "0" : "1");
    setOpen(!open);
  };
  const show = () => {
    localStorage.setItem(OPEN_KEY, "1");
    setOpen(true);
  };
  return { open, toggle, show };
}
