// Settings → Slack's voice section on the phone: the guide to read, with nothing to learn or save.
import { render, screen } from "@testing-library/react";
import { invoke } from "@tauri-apps/api/core";
import { expect, test, vi } from "vitest";
import { SlackVoiceSection } from "./SlackVoice";

vi.mock("../transport", async (original) => ({ ...(await original<typeof import("../transport")>()), isRemote: true }));

test("on the phone the guide is read only, with no Learn or Save", async () => {
  vi.mocked(invoke).mockResolvedValue({ guide: "Short.", messages: 200, learned_at: 1765900000 });
  render(<SlackVoiceSection />);
  const guide = (await screen.findByRole("textbox", { name: "Your voice" })) as HTMLTextAreaElement;
  expect(guide.readOnly).toBe(true);
  expect(guide.value).toBe("Short.");
  expect(screen.getAllByRole("button").map((b) => b.getAttribute("aria-label"))).toEqual(["Help: Your voice"]);
});
