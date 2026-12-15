// On the phone web page and for a guest, the page runs outside the Mac app: no microphone button, even where the
// browser has speech recognition.
import { render, screen } from "@testing-library/react";
import { useRef, useState } from "react";
import { expect, test, vi } from "vitest";

vi.mock("./transport", async (original) => ({ ...(await original<typeof import("./transport")>()), isRemote: true }));

test("the page outside the Mac app has no microphone button", async () => {
  (window as unknown as { webkitSpeechRecognition: unknown }).webkitSpeechRecognition = class {};
  const { MicButton, useDictation } = await import("./dictation");
  function Box() {
    const [text, setText] = useState("");
    const dictation = useDictation(useRef(null), text, setText, () => {});
    return <MicButton dictation={dictation} />;
  }
  render(<Box />);
  expect(screen.queryByRole("button")).toBeNull();
});
