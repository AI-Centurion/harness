import { fireEvent } from "@testing-library/react";
import { expect, test } from "vitest";
import { item, brief, menu, options } from "./queue.helpers";

const persona = (name: string) => ({ name, description: "", model: "", tools: "", body: "", role: "" });

test("an item without a model offers No model and every model; one with a model offers only the models", async () => {
  const { p, rerender } = await brief();
  expect(menu("Model")!.className).toBe("queue-badge model");
  expect(menu("Model")!.title).toBe("Model");
  expect(menu("Model")!.value).toBe("");
  expect(options("Model")).toEqual([["", "No model"], ["fable", "fable"], ["opus", "opus"], ["sonnet", "sonnet"], ["haiku", "haiku"]]);
  fireEvent.change(menu("Model")!, { target: { value: "haiku" } });
  expect(p.call).toHaveBeenLastCalledWith("set_queue_item", { id: 7, field: "model", value: "haiku" });
  await rerender({ item: item({ model: "opus", model_reason: "Small change" }) });
  expect(menu("Model")!.value).toBe("opus");
  expect(menu("Model")!.title).toBe("Small change");
  expect(options("Model").map(([v]) => v)).toEqual(["fable", "opus", "sonnet", "haiku"]);
});

test("the persona menu lists the personas and keeps one that is no longer among them", async () => {
  const { p, rerender } = await brief();
  expect(menu("Persona")!.className).toBe("queue-badge");
  expect(menu("Persona")!.value).toBe("");
  expect(options("Persona")).toEqual([["", "No persona"]]);
  await rerender({ personas: [persona("reviewer"), persona("writer")] });
  expect(options("Persona")).toEqual([["", "No persona"], ["reviewer", "reviewer"], ["writer", "writer"]]);
  fireEvent.change(menu("Persona")!, { target: { value: "writer" } });
  expect(p.call).toHaveBeenLastCalledWith("set_queue_item", { id: 7, field: "persona", value: "writer" });
  await rerender({ personas: [persona("reviewer"), persona("writer")], item: item({ persona: "writer" }) });
  expect(menu("Persona")!.value).toBe("writer");
  expect(options("Persona")).toEqual([["", "No persona"], ["reviewer", "reviewer"], ["writer", "writer"]]);
  await rerender({ personas: [persona("reviewer")], item: item({ persona: "gone" }) });
  expect(options("Persona")).toEqual([["", "No persona"], ["reviewer", "reviewer"], ["gone", "gone"]]);
  expect(menu("Persona")!.value).toBe("gone");
  await rerender({ personas: null, item: item({ persona: "gone" }) });
  expect(options("Persona")).toEqual([["", "No persona"], ["gone", "gone"]]);
});

test("the size menu shows only on a sized item, and changes its size", async () => {
  const { p, rerender } = await brief();
  expect(menu("Size")).toBeNull();
  await rerender({ item: item({ size: "small" }) });
  expect(menu("Size")!.className).toBe("queue-badge");
  expect(menu("Size")!.value).toBe("small");
  expect(options("Size").map(([v]) => v)).toEqual(["paper cut", "small", "large", "x-large"]);
  fireEvent.change(menu("Size")!, { target: { value: "large" } });
  expect(p.call).toHaveBeenLastCalledWith("set_queue_item", { id: 7, field: "size", value: "large" });
  expect(menu("Model")!.closest(".queue-badges")!.querySelectorAll("select").length).toBe(4);
});
