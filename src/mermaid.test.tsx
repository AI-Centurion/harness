// MermaidDiagram: a ```mermaid block drawn as its diagram, with its source as code until then or when it cannot be.
import { act, render, screen } from "@testing-library/react";
import { expect, test, vi } from "vitest";
import { MermaidDiagram } from "./mermaid";

const mermaid = vi.hoisted(() => ({ initialize: vi.fn(), render: vi.fn() }));
vi.mock("mermaid", () => ({ default: mermaid }));

function later<T>() {
  let resolve!: (v: T) => void;
  let reject!: (e: unknown) => void;
  const promise = new Promise<T>((res, rej) => ((resolve = res), (reject = rej)));
  return { promise, resolve, reject };
}

test("shows the source until the diagram is drawn, then the drawing, loading Mermaid once in strict mode", async () => {
  const first = later<{ svg: string }>();
  mermaid.render.mockReturnValueOnce(first.promise).mockResolvedValueOnce({ svg: "<svg><text>B</text></svg>" });
  const { container } = render(
    <>
      <MermaidDiagram source="graph TD; A-->B" />
      <MermaidDiagram source="graph TD; B" />
    </>,
  );
  expect(container.querySelector("pre code")!.textContent).toBe("graph TD; A-->B");
  await act(async () => first.resolve({ svg: "<svg><text>A</text></svg>" }));
  expect(screen.getAllByRole("img", { name: "Diagram" }).map((d) => d.textContent)).toEqual(["A", "B"]);
  expect(container.querySelector("pre")).toBeNull();
  expect(mermaid.initialize).toHaveBeenCalledTimes(1);
  expect(mermaid.initialize).toHaveBeenCalledWith({ startOnLoad: false, securityLevel: "strict", theme: "dark", suppressErrorRendering: true });
  const [[idA, srcA], [idB]] = mermaid.render.mock.calls;
  expect(srcA).toBe("graph TD; A-->B");
  expect(idA).toMatch(/^mermaid-\d+$/);
  expect(idB).not.toBe(idA);
});

test("a diagram that cannot be drawn keeps its source and says why", async () => {
  mermaid.render.mockRejectedValueOnce(new Error("Parse error on line 1")).mockRejectedValueOnce("bad");
  render(
    <>
      <MermaidDiagram source="nonsense" />
      <MermaidDiagram source="more nonsense" />
    </>,
  );
  expect(await screen.findByText("Diagram not drawn: Parse error on line 1")).toBeTruthy();
  expect(await screen.findByText("Diagram not drawn: bad")).toBeTruthy();
  expect(screen.getByText("nonsense").tagName).toBe("CODE");
});

test("a diagram that has gone away drops a drawing or failure that comes later", async () => {
  const drawn = later<{ svg: string }>();
  const failed = later<{ svg: string }>();
  mermaid.render.mockReturnValueOnce(drawn.promise).mockReturnValueOnce(failed.promise);
  const errors = vi.spyOn(console, "error");
  const a = render(<MermaidDiagram source="graph A" />);
  const b = render(<MermaidDiagram source="graph B" />);
  await act(async () => {});
  a.unmount();
  b.unmount();
  await act(async () => (drawn.resolve({ svg: "<svg/>" }), failed.reject(new Error("late"))));
  expect(errors).not.toHaveBeenCalled();
});
