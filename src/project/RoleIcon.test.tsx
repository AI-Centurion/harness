import { render, screen } from "@testing-library/react";
import { expect, test } from "vitest";
import { RoleIcon } from "./RoleIcon";

test.each([
  ["messaging", "Messaging or email conversation"],
  ["judge", "Judge"],
  ["triager", "Triager"],
  ["context-mapper", "Context mapper"],
  ["issue-report", "Issue report"],
])("the %s role's icon is read out as %s", (role, name) => {
  render(<RoleIcon role={role} />);
  expect(screen.getByRole("img", { name })).toBeTruthy();
});

test("a role without an icon shows nothing", () => {
  expect(render(<RoleIcon role="worker" />).container.innerHTML).toBe("");
});
