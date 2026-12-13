// Markdown's diagrams and images: ```mermaid blocks, images linked from a pull request, and images in the repository.
import { act, fireEvent, render, screen } from "@testing-library/react";
import { invoke } from "@tauri-apps/api/core";
import { expect, test, vi } from "vitest";
import { Markdown, RepoImage, repoImagePath } from "./markdown";

const mermaid = vi.hoisted(() => ({ initialize: vi.fn(), render: vi.fn(async () => ({ svg: "<svg><text>drawn</text></svg>" })) }));
vi.mock("mermaid", () => ({ default: mermaid }));

// Images are cached by repository and link for the whole run, so each test uses its own repository folder.
let repos = 0;
const repo = () => `/src/repo-${++repos}`;
function answer(over: Record<string, (args: Record<string, string>) => unknown>) {
  vi.mocked(invoke).mockImplementation((async (cmd: string, args?: Record<string, string>) => over[cmd]?.(args!)) as typeof invoke);
}
const calls = (cmd: string) => vi.mocked(invoke).mock.calls.filter(([c]) => c === cmd).map(([, a]) => a);

test.each([
  ["docs/guide.md", "shot.png", "docs/shot.png"],
  ["docs/guide.md", "./img/shot.png", "docs/img/shot.png"],
  ["docs/guide.md", "../img//shot.png", "img/shot.png"],
  ["docs/guide.md", "/img/shot.png", "img/shot.png"],
  ["guide.md", "shot%20one.png?raw=1#top", "shot one.png"],
  ["guide.md", "../shot.png", null],
  ["docs/guide.md", "..", null],
  ["guide.md", "https://example.com/a.png", null],
  ["guide.md", "data:image/png;base64,AAAA", null],
  ["guide.md", "//example.com/a.png", null],
  ["guide.md", "%E0%A4%A.png", null],
  ["guide.md", "#top", null],
])("in %s, the link %s is the repository's %s", (file, src, path) => {
  expect(repoImagePath(file, src)).toBe(path);
});

// jsdom has no ResizeObserver, which a code block's copy buttons use.
vi.stubGlobal("ResizeObserver", class { observe() {} disconnect() {} });

test("a ```mermaid block is drawn as its diagram, and another language stays code", async () => {
  const { container } = render(<Markdown text={"```mermaid\ngraph TD; A-->B\n```\n\n```js\nlet a = 1;\n```"} />);
  expect((await screen.findByRole("img", { name: "Diagram" })).textContent).toBe("drawn");
  expect(mermaid.render).toHaveBeenCalledWith(expect.any(String), "graph TD; A-->B");
  expect(container.querySelector("pre code")!.textContent).toBe("let a = 1;\n");
  expect(container.querySelectorAll(".copy-box")).toHaveLength(2);
});

test("without a repository an image shows as its alt text and nothing is fetched", () => {
  render(<Markdown text="![A shot](shot.png)" />);
  expect(screen.getByText("A shot")).toBeTruthy();
  expect(invoke).not.toHaveBeenCalled();
});

test("a file's relative image comes from the repository at its commit; a web link and a plain text's links go through the pull request", async () => {
  const cwd = repo();
  answer({ pull_request_file_image: ({ path }) => `data:image/png;base64,${path}`, pull_request_image: ({ url }) => `data:image/png;base64,${url}` });
  render(<Markdown cwd={cwd} file={{ reference: "abc", path: "docs/guide.md" }} text="![Local](img/a.png) ![Web](https://example.com/b.png)" />);
  expect(((await screen.findByAltText("Local")) as HTMLImageElement).src).toBe("data:image/png;base64,docs/img/a.png");
  expect(((await screen.findByAltText("Web")) as HTMLImageElement).src).toBe("data:image/png;base64,https://example.com/b.png");
  expect(calls("pull_request_file_image")).toEqual([{ cwd, reference: "abc", path: "docs/img/a.png" }]);
  render(<Markdown cwd={cwd} text="![Plain](img/c.png)" />);
  expect(((await screen.findByAltText("Plain")) as HTMLImageElement).src).toBe("data:image/png;base64,img/c.png");
  expect(calls("pull_request_image")).toEqual([{ cwd, url: "https://example.com/b.png" }, { cwd, url: "img/c.png" }]);
});

test("a pull request image that cannot be fetched says why, and links to a web address", async () => {
  const cwd = repo();
  answer({ pull_request_image: () => Promise.reject("HTTP 404") });
  const { container } = render(<Markdown cwd={cwd} html text={'![Web](https://example.com/b.png) ![](https://example.com/c.png) ![Local](c.png) <img alt="None">'} />);
  expect(await screen.findAllByText("(image not shown: HTTP 404)")).toHaveLength(3);
  const links = [...container.querySelectorAll("a")];
  expect(links.map((a) => a.textContent)).toEqual(["Web", "https://example.com/c.png"]);
  fireEvent.click(links[0]);
  expect(invoke).toHaveBeenCalledWith("open_url", { url: "https://example.com/b.png" });
  expect(container.textContent).toContain("Local (image not shown: HTTP 404)");
  expect(container.textContent).toContain("None");
  expect(calls("pull_request_image")).toHaveLength(3);
});

test("an image fetched once shows at once the next time, and a failed one is fetched again", async () => {
  const cwd = repo();
  let tries = 0;
  answer({ pull_request_file_image: () => (++tries === 1 ? Promise.reject("busy") : "data:image/png;base64,BBBB") });
  const first = render(<RepoImage cwd={cwd} reference="abc" path="a.png" alt="A" />);
  expect(await screen.findByText("(image not shown: busy)")).toBeTruthy();
  first.unmount();
  const second = render(<RepoImage cwd={cwd} reference="abc" path="a.png" alt="A" />);
  expect(second.container.textContent).toBe("A");
  expect(((await screen.findByAltText("A")) as HTMLImageElement).src).toBe("data:image/png;base64,BBBB");
  second.unmount();
  render(<RepoImage cwd={cwd} reference="abc" path="a.png" alt="A" />);
  expect((screen.getByAltText("A") as HTMLImageElement).src).toBe("data:image/png;base64,BBBB");
  expect(tries).toBe(2);
});

test("an image that has gone away drops a late answer", async () => {
  let settle!: (url: string) => void;
  answer({ pull_request_file_image: () => new Promise((res) => (settle = res)) });
  const errors = vi.spyOn(console, "error");
  const { unmount } = render(<RepoImage cwd={repo()} reference="abc" path="a.png" />);
  unmount();
  await act(async () => settle("data:image/png;base64,CCCC"));
  expect(errors).not.toHaveBeenCalled();
});

test("a <pre> without code, and an empty code block, show as they are with copy buttons", () => {
  const { container } = render(<Markdown html text={"<pre>plain</pre>\n\n```\n```"} />);
  expect([...container.querySelectorAll(".copy-box pre")].map((p) => p.textContent)).toEqual(["plain", ""]);
  expect(mermaid.render).not.toHaveBeenCalled();
});
