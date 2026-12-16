import { expect, test } from "vitest";
import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import App from "../App";
import { project, pr, item, serve, select } from "./App.helpers";

test("opening a pull request and then an agent highlights only the row that is open", async () => {
  serve({ projects: [project("p1", "Alpha")], queue: [item(7, "p1", { worker_pane: "%7" })], listed: true, more: { pull_requests: () => [pr(5)], save_collapsed_groups: () => null, save_seen: () => null } });
  select("p1");
  render(<App />);
  const current = () => document.querySelectorAll("aside button.line[aria-current='true'], aside button.item[aria-current='true']");
  const rowButton = (label: RegExp) => screen.getAllByText(label).map((e) => e.closest("button")).find((b) => b?.closest("aside"))!;
  fireEvent.click(await waitFor(() => rowButton(/item 7/)));
  await waitFor(() => expect(rowButton(/item 7/).getAttribute("aria-current")).toBe("true"));
  fireEvent.click(rowButton(/#5/));
  await waitFor(() => expect(rowButton(/#5/).getAttribute("aria-current")).toBe("true"));
  fireEvent.click(rowButton(/item 7/));
  await waitFor(() => expect(rowButton(/item 7/).getAttribute("aria-current")).toBe("true"));
  expect(rowButton(/#5/).getAttribute("aria-current")).toBeNull();
  expect(current()).toHaveLength(1);
  fireEvent.click(rowButton(/#5/));
  await waitFor(() => expect(rowButton(/#5/).getAttribute("aria-current")).toBe("true"));
  expect(rowButton(/item 7/).getAttribute("aria-current")).toBeNull();
  expect(current()).toHaveLength(1);
});
