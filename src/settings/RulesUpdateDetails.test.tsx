// The last rules update in Settings: what came in, what of the user's was kept, and restoring the rules from before it.
import { act, fireEvent, render, screen, within } from "@testing-library/react";
import { expect, test, vi } from "vitest";
import * as transport from "../transport";

vi.mock("../transport", () => ({ invoke: vi.fn() }));
import { RulesUpdateDetails } from "./RulesUpdateDetails";

const update = {
  incoming_rules: ["- Merge the base branch first.", "## Keys - and secrets", "10. Keep them in the keychain.", "2) Never print them."],
  kept_rules: [
    { yours: "* Push often.", default: "+ Push when done." },
    { yours: null, default: "- Link every URL." },
    { yours: "- My own wording.", default: null },
  ],
  replaced_rules: "- Mine.",
  seen: true,
};

// Renders the details with `answers` for each command, and waits for the first answer.
async function renderDetails(answers: Record<string, () => Promise<unknown>>, open = false) {
  vi.mocked(transport.invoke).mockImplementation(((cmd: string) => answers[cmd]()) as typeof transport.invoke);
  const onRestored = vi.fn();
  const view = render(<RulesUpdateDetails open={open} onRestored={onRestored} />);
  await act(async () => {});
  return { ...view, onRestored };
}

const items = (section: string) => within(screen.getByRole("region", { name: section })).getAllByRole("listitem").map((li) => li.textContent);

test("shows nothing while there is no update", async () => {
  const { container } = await renderDetails({ rules_last_update: async () => null });
  expect(container.innerHTML).toBe("");
});

test("shows the error when the update cannot be read", async () => {
  const { container } = await renderDetails({ rules_last_update: () => Promise.reject(new Error("no database")) });
  expect(container.textContent).toBe("Error: no database");
});

test("lists the rules that came in and the user's kept ones beside the default's, without list markers", async () => {
  const { container } = await renderDetails({ rules_last_update: async () => update });
  expect(container.querySelector("summary")?.textContent).toBe("Last update: 4 rules came in, 3 rules of yours kept");
  expect(items("Came in")).toEqual(["Merge the base branch first.", "## Keys - and secrets", "Keep them in the keychain.", "Never print them."]);
  expect(items("Yours, kept")).toEqual(["Push often.Default: Push when done.", "RemovedDefault: Link every URL.", "My own wording.Default: removed"]);
  expect(container.querySelector("details")?.open).toBe(false);
});

test("counts one rule in the singular and leaves out empty lists", async () => {
  const { container } = await renderDetails({ rules_last_update: async () => ({ ...update, incoming_rules: ["- One."], kept_rules: [] }) }, true);
  expect(container.querySelector("summary")?.textContent).toBe("Last update: 1 rule came in, 0 rules of yours kept");
  expect(items("Came in")).toEqual(["One."]);
  expect(screen.queryByRole("region", { name: "Yours, kept" })).toBeNull();
  expect(container.querySelector("details")?.open).toBe(true);
});

test("leaves out the Came in list when nothing came in, and lists a single kept rule", async () => {
  await renderDetails({ rules_last_update: async () => ({ ...update, incoming_rules: [], kept_rules: [update.kept_rules[0]] }) });
  expect(screen.queryByRole("region", { name: "Came in" })).toBeNull();
  expect(items("Yours, kept")).toEqual(["Push often.Default: Push when done."]);
});

test("restoring asks first, then gives the old rules and hides the update", async () => {
  const restore = vi.fn(async () => "- Mine.");
  const { container, onRestored } = await renderDetails({ rules_last_update: async () => update, restore_rules_before_update: restore });
  fireEvent.click(screen.getByRole("button", { name: "Restore previous rules" }));
  expect(screen.getByText("Put back your rules from before this update?")).toBeTruthy();
  expect(restore).not.toHaveBeenCalled();
  await act(async () => fireEvent.click(screen.getByRole("button", { name: "Restore" })));
  expect(onRestored).toHaveBeenCalledWith("- Mine.");
  expect(container.innerHTML).toBe("");
});

test("cancelling the restore brings the button back", async () => {
  await renderDetails({ rules_last_update: async () => update });
  fireEvent.click(screen.getByRole("button", { name: "Restore previous rules" }));
  fireEvent.click(screen.getByRole("button", { name: "Cancel" }));
  expect(screen.queryByText("Put back your rules from before this update?")).toBeNull();
  expect(screen.getByRole("button", { name: "Restore previous rules" })).toBeTruthy();
});

test("a failed restore keeps the update and shows the error", async () => {
  const { container, onRestored } = await renderDetails({ rules_last_update: async () => update, restore_rules_before_update: () => Promise.reject("There is no rules update to undo.") });
  fireEvent.click(screen.getByRole("button", { name: "Restore previous rules" }));
  await act(async () => fireEvent.click(screen.getByRole("button", { name: "Restore" })));
  expect(onRestored).not.toHaveBeenCalled();
  expect(container.querySelector("summary")).toBeTruthy();
  expect(container.querySelector(".error")?.textContent).toBe("There is no rules update to undo.");
  expect(screen.getByRole("button", { name: "Restore previous rules" })).toBeTruthy();
});
