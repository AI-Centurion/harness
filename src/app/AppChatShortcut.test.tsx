import { expect, test, vi } from "vitest";
import { fireEvent, render, waitFor } from "@testing-library/react";
import App from "../App";
import { OWNER_ME } from "../mock/shared";
import { serve, select, chatsFor, THREE } from "./App.helpers";

// Cmd+Shift+C on a Mac opens the queue drawer if shut, then folds and unfolds the chat under the queue.
vi.mock("./Sidebar", async (original) => ({ ...(await original<typeof import("./Sidebar")>()), isMac: true }));

test("Cmd+Shift+C folds and unfolds the chat under the queue", async () => {
  select("p1");
  serve({ projects: THREE, shared: chatsFor(OWNER_ME) });
  render(<App />);
  await waitFor(() => expect(document.querySelector("#queue > #chat")).not.toBeNull());
  const chat = () => document.getElementById("chat")?.dataset.open;
  const press = () => fireEvent.keyDown(document.body, { key: "C", metaKey: true, shiftKey: true });
  // The test window counts as narrow: the first press opens the queue drawer, the next ones fold and unfold the chat.
  press();
  await waitFor(() => expect(document.querySelector(".queue-backdrop")).not.toBeNull());
  press();
  await waitFor(() => expect(chat()).toBe("false"));
  press();
  await waitFor(() => expect(chat()).toBe("true"));
});
