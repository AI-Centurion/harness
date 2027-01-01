// The sidebar's line after a rules update: shown only until it is clicked, and the click marks it seen and opens it.
import { act, fireEvent, render, screen } from "@testing-library/react";
import { expect, test, vi } from "vitest";
import * as transport from "../transport";

vi.mock("../transport", () => ({ poll: vi.fn(), invoke: vi.fn() }));
import { RulesUpdateNotice } from "./RulesUpdateNotice";

const update = { incoming_rules: ["- Merge the base branch first."], kept_rules: [], replaced_rules: "- Mine.", seen: false };

test("shows nothing while there is no rules update", async () => {
  vi.mocked(transport.poll).mockResolvedValue(null);
  const { container } = render(<RulesUpdateNotice onOpen={() => {}} />);
  await act(async () => {});
  expect(container.innerHTML).toBe("");
});

test("shows nothing for an update already seen", async () => {
  vi.mocked(transport.poll).mockResolvedValue({ ...update, seen: true });
  const { container } = render(<RulesUpdateNotice onOpen={() => {}} />);
  await act(async () => {});
  expect(container.innerHTML).toBe("");
});

test("a click on a new update marks it seen, opens it and hides the line", async () => {
  vi.mocked(transport.poll).mockResolvedValue(update);
  vi.mocked(transport.invoke).mockResolvedValue(undefined);
  const onOpen = vi.fn();
  const { container } = render(<RulesUpdateNotice onOpen={onOpen} />);
  await act(async () => {});
  expect(transport.poll).toHaveBeenCalledWith("rules_last_update");
  fireEvent.click(screen.getByRole("button", { name: "Rules for agents updated" }));
  expect(transport.invoke).toHaveBeenCalledWith("mark_rules_update_seen");
  expect(onOpen).toHaveBeenCalled();
  expect(container.innerHTML).toBe("");
});

test("shows nothing before the first answer", () => {
  vi.mocked(transport.poll).mockReturnValue(new Promise(() => {}));
  const { container } = render(<RulesUpdateNotice onOpen={() => {}} />);
  expect(container.innerHTML).toBe("");
});

test("shows nothing when the update cannot be read", async () => {
  vi.mocked(transport.poll).mockRejectedValue("no database");
  const { container } = render(<RulesUpdateNotice onOpen={() => {}} />);
  await act(async () => {});
  expect(container.innerHTML).toBe("");
});

test("the line goes and the update opens though marking it seen fails", async () => {
  vi.mocked(transport.poll).mockResolvedValue(update);
  vi.mocked(transport.invoke).mockRejectedValue("offline");
  const onOpen = vi.fn();
  const { container } = render(<RulesUpdateNotice onOpen={onOpen} />);
  await act(async () => {});
  await act(async () => fireEvent.click(screen.getByRole("button", { name: "Rules for agents updated" })));
  expect(onOpen).toHaveBeenCalledTimes(1);
  expect(container.innerHTML).toBe("");
});
