// The sidebar's line while a new default of the Rules for agents waits: shown only then, and a click opens the talk.
import { act, fireEvent, render, screen } from "@testing-library/react";
import { expect, test, vi } from "vitest";
import * as transport from "../transport";

vi.mock("../transport", () => ({ poll: vi.fn() }));
import { RulesUpdateNotice } from "./RulesUpdateNotice";

test("shows nothing while no rules update waits", async () => {
  vi.mocked(transport.poll).mockResolvedValue(false);
  const { container } = render(<RulesUpdateNotice onOpen={() => {}} />);
  await act(async () => {});
  expect(container.innerHTML).toBe("");
});

test("a waiting update shows a line that opens its conversation", async () => {
  vi.mocked(transport.poll).mockResolvedValue(true);
  const onOpen = vi.fn();
  render(<RulesUpdateNotice onOpen={onOpen} />);
  await act(async () => {});
  expect(transport.poll).toHaveBeenCalledWith("rules_update_pending");
  fireEvent.click(screen.getByRole("button", { name: "New default rules for agents: choose" }));
  expect(onOpen).toHaveBeenCalled();
});

test("shows nothing before the first answer", () => {
  vi.mocked(transport.poll).mockReturnValue(new Promise(() => {}));
  const { container } = render(<RulesUpdateNotice onOpen={() => {}} />);
  expect(container.innerHTML).toBe("");
});
