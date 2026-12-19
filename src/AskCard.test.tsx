import { act, fireEvent, render, screen } from "@testing-library/react";
import { invoke } from "@tauri-apps/api/core";
import { expect, test, vi } from "vitest";
import { AskCard } from "./ask";

type Question = { question: string; header: string; options: { label: string; description: string }[]; multiSelect: boolean };

const q = (over: Partial<Question> = {}): Question => ({
  question: "Which colour?",
  header: "Colour",
  options: [
    { label: "Red", description: "" },
    { label: "Blue", description: "the sky" },
  ],
  multiSelect: false,
  ...over,
});

// `pane` given as undefined stays undefined; left out, the card has the terminal %7.
const card = (questions: Question[], ...rest: [(string | null | undefined)?, boolean?]) => {
  const [pane, screenDialog] = rest;
  return render(
    <AskCard
      asked={{ time: "2026-12-09T10:00:00Z", questions, ...(screenDialog === undefined ? {} : { screen: screenDialog }) }}
      pane={rest.length > 0 ? pane : "%7"}
    />,
  );
};

const choice = (name: RegExp | string) => screen.getByRole("button", { name });
const answerButton = () => screen.getByRole("button", { name: /^(Submit|Submitting…)( \(\d+\))?$/ });
// App.tsx also reports keys and clicks to the Mac (`mac_in_use`); only answers count here.
const sent = () => vi.mocked(invoke).mock.calls.filter(([cmd]) => cmd !== "mac_in_use");
const tab = (name: RegExp | string) => fireEvent.click(screen.getByRole("tab", { name }));
const other = () => screen.getByRole("textbox") as HTMLTextAreaElement;
// Lets a rejected invoke settle and React re-render.
const settle = () => act(async () => {});

test("shows the header, the question and each choice with its description", () => {
  card([q()]);
  expect(screen.getByText("Colour").tagName).toBe("LEGEND");
  expect(screen.getByText("Which colour?")).toBeTruthy();
  const red = choice("Red");
  expect(red.textContent).toBe("Red");
  expect(red.getAttribute("title")).toBeNull();
  const blue = choice(/Blue/);
  expect(blue.textContent).toBe("Blue — the sky");
  expect(blue.getAttribute("title")).toBe("the sky");
  expect(blue.querySelector("span.muted")?.textContent).toBe(" — the sky");
  expect(red.getAttribute("aria-pressed")).toBe("false");
});

test("a question with no header is headed Question", () => {
  card([q({ header: "" })]);
  expect(screen.getByText("Question").tagName).toBe("LEGEND");
});

test("a lone single choice answers on click and then stays disabled", async () => {
  card([q()]);
  expect(screen.queryByRole("button", { name: "Submit" })).toBeNull();
  fireEvent.click(choice(/Blue/));
  expect(sent()).toEqual([["answer_question", { pane: "%7", answers: [{ picks: [2], multi: false, screen: undefined }] }]]);
  expect(choice(/Blue/).getAttribute("aria-pressed")).toBe("true");
  expect(choice("Red").getAttribute("aria-pressed")).toBe("false");
  await settle();
  expect(screen.getByRole("group").hasAttribute("disabled")).toBe(true);
  expect(screen.queryByRole("alert")).toBeNull();
});

test("a lone question shown on screen has no Other field and passes screen on", () => {
  card([q()], "%7", true);
  expect(screen.queryByRole("textbox")).toBeNull();
  fireEvent.click(choice("Red"));
  expect(sent()).toEqual([["answer_question", { pane: "%7", answers: [{ picks: [1], multi: false, screen: true }] }]]);
});

test("a lone question answered in the Other field shows an Submit button that sends the text", async () => {
  card([q()]);
  const other = screen.getByRole("textbox", { name: "Other answer to: Which colour?" });
  expect(other.getAttribute("placeholder")).toBe("Other (Shift+Enter for a new line)");
  fireEvent.change(other, { target: { value: "  " } });
  expect(screen.queryByRole("button", { name: "Submit" })).toBeNull();
  fireEvent.change(other, { target: { value: "Green" } });
  expect((other as HTMLInputElement).value).toBe("Green");
  fireEvent.click(answerButton());
  expect(sent()).toEqual([["answer_question", { pane: "%7", answers: [{ picks: [3], text: "Green" }] }]]);
  expect(answerButton().textContent).toBe("Submitting…");
  expect(answerButton().hasAttribute("disabled")).toBe(true);
});

test("Enter in the Other field answers once the answer is ready, except while composing", () => {
  card([q()]);
  const other = screen.getByRole("textbox");
  fireEvent.keyDown(other, { key: "Enter" });
  expect(sent()).toEqual([]);
  fireEvent.change(other, { target: { value: "Green" } });
  fireEvent.keyDown(other, { key: "a" });
  fireEvent.keyDown(other, { key: "Enter", isComposing: true });
  expect(sent()).toEqual([]);
  fireEvent.keyDown(other, { key: "Enter" });
  expect(sent()).toEqual([["answer_question", { pane: "%7", answers: [{ picks: [3], text: "Green" }] }]]);
});

test("typing in the Other field clears that question's choice, and a choice clears its Other field", () => {
  card([q(), q({ question: "Which size?", header: "Size", options: [{ label: "Small", description: "" }] })]);
  fireEvent.click(choice("Red"));
  tab("Size");
  fireEvent.click(choice("Small"));
  fireEvent.change(other(), { target: { value: "Huge" } });
  expect(choice("Small").getAttribute("aria-pressed")).toBe("false");
  tab(/Colour/);
  expect(choice("Red").getAttribute("aria-pressed")).toBe("true");
  fireEvent.change(other(), { target: { value: "Green" } });
  expect(choice("Red").getAttribute("aria-pressed")).toBe("false");
  fireEvent.click(choice(/Blue/));
  expect(other().value).toBe("");
  expect(choice(/Blue/).getAttribute("aria-pressed")).toBe("true");
  fireEvent.click(choice("Red"));
  expect(choice(/Blue/).getAttribute("aria-pressed")).toBe("false");
  tab(/Size/);
  expect(other().value).toBe("Huge");
  expect(sent()).toEqual([]);
  fireEvent.click(answerButton());
  expect(sent()).toEqual([
    ["answer_question", { pane: "%7", answers: [{ picks: [1], multi: false, screen: undefined }, { picks: [2], text: "Huge" }] }],
  ]);
});

test("several questions wait for every answer before Submit is enabled", () => {
  card([q(), q({ question: "Which size?", header: "Size", options: [{ label: "Small", description: "" }] })]);
  expect(answerButton().textContent).toBe("Submit (2)");
  expect(answerButton().hasAttribute("disabled")).toBe(true);
  fireEvent.click(choice("Red"));
  expect(answerButton().textContent).toBe("Submit (1)");
  expect(answerButton().hasAttribute("disabled")).toBe(true);
  tab("Size");
  fireEvent.change(other(), { target: { value: " " } });
  expect(answerButton().hasAttribute("disabled")).toBe(true);
  fireEvent.keyDown(other(), { key: "Enter" });
  expect(sent()).toEqual([]);
  fireEvent.click(choice("Small"));
  expect(answerButton().hasAttribute("disabled")).toBe(false);
});

test("a multiple choice question toggles its boxes and has no Other field", () => {
  card([q({ multiSelect: true })]);
  expect(screen.queryByRole("textbox")).toBeNull();
  expect(choice("☐ Red")).toBeTruthy();
  expect(answerButton().hasAttribute("disabled")).toBe(true);
  fireEvent.click(choice("☐ Red"));
  fireEvent.click(choice(/☐ Blue/));
  expect(choice("☑ Red").getAttribute("aria-pressed")).toBe("true");
  expect(sent()).toEqual([]);
  fireEvent.click(choice("☑ Red"));
  expect(choice("☐ Red").getAttribute("aria-pressed")).toBe("false");
  expect(choice(/☑ Blue/).textContent).toBe("☑ Blue — the sky");
  fireEvent.click(answerButton());
  expect(sent()).toEqual([["answer_question", { pane: "%7", answers: [{ picks: [2], multi: true, screen: undefined }] }]]);
});

test("a multiple choice question keeps the Other text of another question", () => {
  card([q(), q({ question: "Which sizes?", header: "Sizes", options: [{ label: "Small", description: "" }], multiSelect: true })]);
  fireEvent.change(other(), { target: { value: "Green" } });
  tab("Sizes");
  fireEvent.click(choice("☐ Small"));
  tab(/Colour/);
  expect(other().value).toBe("Green");
  fireEvent.keyDown(other(), { key: "Enter" });
  expect(sent()).toEqual([
    ["answer_question", { pane: "%7", answers: [{ picks: [3], text: "Green" }, { picks: [1], multi: true, screen: undefined }] }],
  ]);
});

test("a failed answer shows the error and enables the card again", async () => {
  vi.mocked(invoke).mockRejectedValueOnce("The pane is gone.");
  card([q(), q({ question: "Which size?", header: "Size", options: [{ label: "Small", description: "" }] })]);
  fireEvent.click(choice("Red"));
  tab("Size");
  fireEvent.click(choice("Small"));
  fireEvent.click(answerButton());
  await settle();
  expect(screen.getByRole("alert").textContent).toBe("The pane is gone.");
  expect(screen.getByRole("alert").className).toBe("error");
  expect(answerButton().textContent).toBe("Submit");
  expect(answerButton().hasAttribute("disabled")).toBe(false);
  for (const g of screen.getAllByRole("group", { hidden: true })) expect(g.hasAttribute("disabled")).toBe(false);
  fireEvent.click(answerButton());
  expect(screen.queryByRole("alert")).toBeNull();
  expect(sent().length).toBe(2);
});

test("a failed lone answer re-enables the choices", async () => {
  vi.mocked(invoke).mockRejectedValueOnce(new Error("no"));
  card([q()]);
  fireEvent.click(choice("Red"));
  await settle();
  expect(screen.getByRole("alert").textContent).toBe("Error: no");
  expect(screen.getByRole("group").hasAttribute("disabled")).toBe(false);
});

test("a lone question with Other text keeps its Submit button enabled until sent", async () => {
  vi.mocked(invoke).mockRejectedValueOnce("x");
  card([q()]);
  fireEvent.change(screen.getByRole("textbox"), { target: { value: "Green" } });
  expect(answerButton().hasAttribute("disabled")).toBe(false);
  fireEvent.click(answerButton());
  await settle();
  expect(answerButton().textContent).toBe("Submit");
  expect(answerButton().hasAttribute("disabled")).toBe(false);
});

test.each([null, undefined])("an agent with no terminal (%s) shows why and sends nothing", (pane) => {
  card([q()], pane);
  expect(screen.getByText("This agent has no terminal of its own, so the question cannot be answered here.").className).toBe("muted");
  expect(screen.getByRole("group").hasAttribute("disabled")).toBe(true);
  // A disabled fieldset stops a real click; the event is sent anyway to reach answer's own guard.
  fireEvent.click(choice("Red"));
  fireEvent.change(screen.getByRole("textbox"), { target: { value: "Green" } });
  expect(answerButton().hasAttribute("disabled")).toBe(true);
  fireEvent.keyDown(screen.getByRole("textbox"), { key: "Enter" });
  expect(sent()).toEqual([]);
  expect(answerButton().textContent).toBe("Submit");
});

test("several questions with no terminal keep Submit disabled once ready", () => {
  card([q({ multiSelect: true })], null);
  fireEvent.click(choice("☐ Red"));
  expect(answerButton().hasAttribute("disabled")).toBe(true);
});

test("several questions show one tab each, one question at a time, ticked once answered", () => {
  card([q(), q({ question: "Which size?", header: "", options: [{ label: "Small", description: "" }] })]);
  expect(screen.getAllByRole("tab").map((t) => t.textContent)).toEqual(["Colour", "Question 2"]);
  const shown = (text: string) => !screen.getByText(text).closest("fieldset")?.hidden;
  expect(shown("Which colour?")).toBe(true);
  expect(shown("Which size?")).toBe(false);
  fireEvent.click(choice("Red"));
  expect(screen.getAllByRole("tab").map((t) => t.textContent)).toEqual(["✓ Colour", "Question 2"]);
  fireEvent.keyDown(screen.getByRole("tab", { selected: true }), { key: "ArrowLeft" });
  expect(screen.getByRole("tab", { selected: true }).textContent).toBe("✓ Colour");
  fireEvent.keyDown(screen.getByRole("tab", { selected: true }), { key: "ArrowRight" });
  expect(screen.getByRole("tab", { selected: true }).textContent).toBe("Question 2");
  expect(document.activeElement).toBe(screen.getByRole("tab", { selected: true }));
  expect(shown("Which size?")).toBe(true);
  expect(shown("Which colour?")).toBe(false);
  fireEvent.keyDown(screen.getByRole("tab", { selected: true }), { key: "ArrowRight" });
  expect(screen.getByRole("tab", { selected: true }).textContent).toBe("✓ Colour");
  expect(choice("Red").getAttribute("aria-pressed")).toBe("true");
});

test("a lone question has no tabs", () => {
  card([q()]);
  expect(screen.queryByRole("tablist")).toBeNull();
});

test("the Other field is a text area where Shift+Enter starts a new line instead of answering", () => {
  card([q()]);
  expect(other().tagName).toBe("TEXTAREA");
  fireEvent.change(other(), { target: { value: "Green" } });
  fireEvent.keyDown(other(), { key: "Enter", shiftKey: true });
  expect(sent()).toEqual([]);
});

test("Dismiss presses Escape in the agent's terminal and locks the card", async () => {
  card([q()]);
  fireEvent.click(screen.getByRole("button", { name: "Dismiss" }));
  expect(sent()).toEqual([["interrupt_pane", { pane: "%7" }]]);
  await settle();
  expect(screen.getByRole("button", { name: "Dismiss" }).hasAttribute("disabled")).toBe(true);
  expect(screen.getByRole("group").hasAttribute("disabled")).toBe(true);
});

test("a failed Dismiss shows the error and enables the card again", async () => {
  vi.mocked(invoke).mockRejectedValueOnce("The pane is gone.");
  card([q()]);
  fireEvent.click(screen.getByRole("button", { name: "Dismiss" }));
  await settle();
  expect(screen.getByRole("alert").textContent).toBe("The pane is gone.");
  expect(screen.getByRole("button", { name: "Dismiss" }).hasAttribute("disabled")).toBe(false);
});

test("an agent with no terminal cannot dismiss", () => {
  card([q()], null);
  expect(screen.getByRole("button", { name: "Dismiss" }).hasAttribute("disabled")).toBe(true);
});

const three = () => [
  q(),
  q({ question: "Which size?", header: "Size", options: [{ label: "Small", description: "" }] }),
  q({ question: "Which fruit?", header: "Fruit", options: [{ label: "Apple", description: "" }] }),
];

test("Submit counts the unanswered questions down to plain Submit", () => {
  card(three());
  expect(answerButton().textContent).toBe("Submit (3)");
  fireEvent.click(choice("Red"));
  expect(answerButton().textContent).toBe("Submit (2)");
  fireEvent.click(choice("Small"));
  fireEvent.click(choice("Apple"));
  expect(answerButton().textContent).toBe("Submit");
  expect(answerButton().hasAttribute("disabled")).toBe(false);
});

test("a click on a choice moves to the next unanswered tab, wrapping round", () => {
  card(three());
  tab("Fruit");
  fireEvent.click(choice("Apple"));
  expect(screen.getByRole("tab", { name: /Colour/ }).getAttribute("aria-selected")).toBe("true");
  fireEvent.click(choice("Red"));
  expect(screen.getByRole("tab", { name: /Size/ }).getAttribute("aria-selected")).toBe("true");
  fireEvent.click(choice("Small"));
  expect(screen.getByRole("tab", { name: /Size/ }).getAttribute("aria-selected")).toBe("true");
});

test("Enter in Other goes to the next unanswered tab, and sends once none are left", () => {
  card(three());
  fireEvent.change(other(), { target: { value: "Green" } });
  fireEvent.keyDown(other(), { key: "Enter" });
  expect(screen.getByRole("tab", { name: /Size/ }).getAttribute("aria-selected")).toBe("true");
  fireEvent.click(choice("Small"));
  fireEvent.click(choice("Apple"));
  tab(/Colour/);
  expect(sent()).toEqual([]);
  fireEvent.keyDown(other(), { key: "Enter" });
  expect(sent().length).toBe(1);
});

test("restores saved picks and clears them once answered", async () => {
  vi.mocked(invoke).mockImplementation(async (cmd) => (cmd === "get_project_state" ? { "ask:%7:t": { picks: [[], [2]], other: ["hi", ""], tab: 1 } } : undefined));
  const questions = [q(), q({ question: "Size?", header: "Size" })];
  render(<AskCard asked={{ time: "t", questions }} pane="%7" project="p" />);
  await settle();
  expect(screen.getByRole("tab", { name: /Size/ }).getAttribute("aria-selected")).toBe("true");
  tab(/Colour/);
  expect(other().value).toBe("hi");
  fireEvent.click(answerButton());
  await settle();
  expect(vi.mocked(invoke)).toHaveBeenCalledWith("save_project_state", { id: "p", state: { "ask:%7:t": null } });
});
