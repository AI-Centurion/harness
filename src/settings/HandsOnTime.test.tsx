import { fireEvent, render, screen } from "@testing-library/react";
import { expect, test, vi } from "vitest";
import { HandsOnTime } from "./HandsOnTime";
import { backend } from "../chat/chat.helpers";

test("a click, Enter or Space on the activity graph opens the metrics of every project", () => {
  backend({ tickets_closed_today: () => [] });
  const onOpen = vi.fn();
  render(<HandsOnTime onOpen={onOpen} />);
  const graph = screen.getByRole("button", { name: /Share of each hour of today/ });
  fireEvent.click(graph);
  fireEvent.keyDown(graph, { key: "Enter" });
  fireEvent.keyDown(graph, { key: " " });
  fireEvent.keyDown(graph, { key: "a" });
  expect(onOpen).toHaveBeenCalledTimes(3);
});
