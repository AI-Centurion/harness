import { act, renderHook } from "@testing-library/react";
import { invoke } from "@tauri-apps/api/core";
import type { ClipboardEvent, DragEvent } from "react";
import { afterEach, beforeEach, describe, expect, test, vi } from "vitest";
import { MAX_IMAGES, useImages } from "./images";

// jsdom has no object URLs; each blob gets blob:1, blob:2… in the order it is shown.
let urls = 0;
const revoked: string[] = [];
beforeEach(() => {
  urls = 0;
  revoked.length = 0;
  URL.createObjectURL = vi.fn(() => `blob:${++urls}`);
  URL.revokeObjectURL = vi.fn((u: string) => void revoked.push(u));
  vi.mocked(invoke).mockImplementation(async (cmd: string) => (cmd === "save_attachment" ? `/tmp/saved-${urls}.png` : undefined));
});
afterEach(() => vi.mocked(invoke).mockReset());

const png = (name = "a.png") => new File([new Uint8Array([1, 2, 3])], name, { type: "image/png" });
const text = (name = "notes.txt") => new File(["hi"], name, { type: "text/plain" });

const hook = (box: HTMLTextAreaElement | null = null) => renderHook(() => useImages({ current: box }));
// Lets the save and its state updates settle.
const settle = () => act(async () => {});

const paste = (files: File[]) => {
  const preventDefault = vi.fn();
  const e = { clipboardData: { files }, preventDefault } as unknown as ClipboardEvent;
  return { e, preventDefault };
};

test("starts empty and not uploading", () => {
  const { result } = hook();
  expect(result.current.images).toEqual([]);
  expect(result.current.note).toBeNull();
  expect(result.current.uploading).toBe(false);
  expect(result.current.ready).toBe(false);
});

test("adding an image shows it uploading, then saves it and shows it ready", async () => {
  const { result } = hook();
  act(() => result.current.add([png("cat.png")]));
  expect(result.current.images).toHaveLength(1);
  expect(result.current.images[0]).toEqual({ id: expect.any(Number), name: "cat.png" });
  expect(result.current.uploading).toBe(true);
  expect(result.current.ready).toBe(false);
  await settle();
  expect(result.current.images[0]).toEqual({ id: expect.any(Number), name: "cat.png", url: "blob:1", path: "/tmp/saved-1.png" });
  expect(result.current.uploading).toBe(false);
  expect(result.current.ready).toBe(true);
  expect(result.current.note).toBeNull();
  expect(vi.mocked(invoke)).toHaveBeenCalledTimes(1);
  expect(vi.mocked(invoke)).toHaveBeenCalledWith("save_attachment", new Uint8Array([1, 2, 3]));
});

test("an image without a name is called Pasted image", () => {
  const { result } = hook();
  act(() => result.current.add([png("")]));
  expect(result.current.images[0].name).toBe("Pasted image");
});

test("each image gets its own id, and updates go to that image only", async () => {
  const { result } = hook();
  act(() => result.current.add([png("a.png"), text("b.txt")]));
  await settle();
  const [a, b] = result.current.images;
  expect(a.id).not.toBe(b.id);
  expect(a).toMatchObject({ name: "a.png", url: "blob:1", path: "/tmp/saved-1.png" });
  expect(a.error).toBeUndefined();
  expect(b).toEqual({ id: b.id, name: "b.txt", error: "This file is not an image. Add a PNG, JPEG, GIF, WebP or HEIC image." });
  expect(result.current.uploading).toBe(false);
  expect(result.current.ready).toBe(true);
});

test("a file that is not an image is shown with its error, not ready and not uploading", async () => {
  const { result } = hook();
  act(() => result.current.add([text()]));
  await settle();
  expect(result.current.images[0].error).toBe("This file is not an image. Add a PNG, JPEG, GIF, WebP or HEIC image.");
  expect(result.current.uploading).toBe(false);
  expect(result.current.ready).toBe(false);
  expect(vi.mocked(invoke)).not.toHaveBeenCalled();
});

test("a failed save is shown as the image's error", async () => {
  vi.mocked(invoke).mockRejectedValue("disk full");
  const { result } = hook();
  act(() => result.current.add([png()]));
  await settle();
  expect(result.current.images[0]).toMatchObject({ url: "blob:1", error: "disk full" });
  expect(result.current.images[0].path).toBeUndefined();
});

test("adding focuses the message box", () => {
  const box = document.createElement("textarea");
  document.body.append(box);
  const { result } = hook(box);
  act(() => result.current.add([]));
  expect(document.activeElement).toBe(box);
  box.remove();
});

test("adding up to the limit leaves no note", () => {
  const { result } = hook();
  act(() => result.current.add(Array.from({ length: MAX_IMAGES }, (_, n) => png(`${n}.png`))));
  expect(result.current.images).toHaveLength(MAX_IMAGES);
  expect(result.current.note).toBeNull();
});

test("adding past the limit keeps the first images that fit and says so", () => {
  const { result } = hook();
  act(() => result.current.add([png("1.png"), png("2.png")]));
  act(() => result.current.add(Array.from({ length: 6 }, (_, n) => png(`x${n}.png`))));
  expect(result.current.images.map((i) => i.name)).toEqual(["1.png", "2.png", "x0.png", "x1.png", "x2.png", "x3.png"]);
  expect(result.current.note).toBe("A message can carry at most 6 images; only the first 4 were added.");
});

test("adding to a full message adds nothing and says so without a count", () => {
  const { result } = hook();
  act(() => result.current.add(Array.from({ length: MAX_IMAGES }, (_, n) => png(`${n}.png`))));
  act(() => result.current.add([png("more.png")]));
  expect(result.current.images).toHaveLength(MAX_IMAGES);
  expect(result.current.images.some((i) => i.name === "more.png")).toBe(false);
  expect(result.current.note).toBe("A message can carry at most 6 images.");
});

test("a later add within the limit clears the note", () => {
  const { result } = hook();
  act(() => result.current.add(Array.from({ length: 7 }, (_, n) => png(`${n}.png`))));
  expect(result.current.note).not.toBeNull();
  act(() => result.current.remove(result.current.images[0].id));
  act(() => result.current.add([]));
  expect(result.current.note).toBeNull();
});

test("removing an image drops it, frees its preview and clears the note", async () => {
  const { result } = hook();
  act(() => result.current.add(Array.from({ length: 7 }, (_, n) => png(`${n}.png`))));
  await settle();
  const [first, second] = result.current.images;
  act(() => result.current.remove(first.id));
  expect(result.current.images.map((i) => i.id)).not.toContain(first.id);
  expect(result.current.images[0].id).toBe(second.id);
  expect(result.current.images).toHaveLength(5);
  expect(result.current.note).toBeNull();
  expect(revoked).toEqual([first.url]);
});

test("removing an image that has no preview frees nothing", () => {
  const { result } = hook();
  act(() => result.current.add([png()]));
  act(() => result.current.remove(result.current.images[0].id));
  expect(result.current.images).toEqual([]);
  expect(URL.revokeObjectURL).not.toHaveBeenCalled();
});

test("removing an id that is not there changes nothing and frees nothing", async () => {
  const { result } = hook();
  act(() => result.current.add([png()]));
  await settle();
  act(() => result.current.remove(-1));
  expect(result.current.images).toHaveLength(1);
  expect(URL.revokeObjectURL).not.toHaveBeenCalled();
});

test("clear drops every image, frees the previews it has and clears the note", async () => {
  const { result } = hook();
  act(() => result.current.add([png("a.png"), text()]));
  await settle();
  act(() => result.current.add(Array.from({ length: 6 }, (_, n) => png(`${n}.png`))));
  expect(result.current.note).not.toBeNull();
  await settle();
  act(() => result.current.clear());
  expect(result.current.images).toEqual([]);
  expect(result.current.note).toBeNull();
  expect(revoked).toEqual(["blob:1", "blob:2", "blob:3", "blob:4", "blob:5"]);
});

test("pasting images adds only the images and stops the paste", () => {
  const { result } = hook();
  const { e, preventDefault } = paste([png("p.png"), text()]);
  act(() => result.current.onPaste(e));
  expect(preventDefault).toHaveBeenCalledTimes(1);
  expect(result.current.images.map((i) => i.name)).toEqual(["p.png"]);
});

test("pasting text with no images pastes as usual", () => {
  const { result } = hook();
  const { e, preventDefault } = paste([text()]);
  act(() => result.current.onPaste(e));
  expect(preventDefault).not.toHaveBeenCalled();
  expect(result.current.images).toEqual([]);
});

test("dropping images adds only the images and stops the drop; dropping no images is left to the browser", () => {
  const { result } = hook();
  const drop = (files: File[]) => {
    const preventDefault = vi.fn();
    act(() => result.current.onDrop({ dataTransfer: { files }, preventDefault } as unknown as DragEvent));
    return preventDefault;
  };
  expect(drop([text()])).not.toHaveBeenCalled();
  expect(drop([png("d.png"), text()])).toHaveBeenCalledTimes(1);
  expect(result.current.images.map((i) => i.name)).toEqual(["d.png"]);
});

test("blocked, a paste or drop of images is stopped, uploads nothing and shows the reason", () => {
  const { result } = renderHook(() => useImages({ current: null }, null, "", "No images here."));
  expect(result.current.blocked).toBe("No images here.");
  const { e, preventDefault } = paste([png("p.png")]);
  act(() => result.current.onPaste(e));
  expect(preventDefault).toHaveBeenCalledTimes(1);
  const dropped = vi.fn();
  act(() => result.current.onDrop({ dataTransfer: { files: [png("d.png")] }, preventDefault: dropped } as unknown as DragEvent));
  expect(dropped).toHaveBeenCalledTimes(1);
  expect(result.current.images).toEqual([]);
  expect(result.current.note).toBe("No images here.");
  expect(vi.mocked(invoke)).not.toHaveBeenCalled();
});

test("blocked, a paste of text with no images pastes as usual", () => {
  const { result } = renderHook(() => useImages({ current: null }, null, "", "No images here."));
  const { e, preventDefault } = paste([text()]);
  act(() => result.current.onPaste(e));
  expect(preventDefault).not.toHaveBeenCalled();
  expect(result.current.note).toBeNull();
});

// Images kept with a draft: saved in the project's state under `draft-images:<key>`, as useDraft keeps the text.
describe("with a project and key", () => {
  let state: Record<string, unknown>;
  beforeEach(() => {
    state = {};
    vi.mocked(invoke).mockImplementation(async (cmd: string, args?: unknown) => {
      const a = args as Record<string, unknown> | undefined;
      if (cmd === "save_attachment") return `/att/saved-${urls}.png`;
      if (cmd === "get_project_state") return { ...state };
      if (cmd === "save_project_state") {
        for (const [k, v] of Object.entries(a!.state as object)) {
          if (v === null) delete state[k];
          else state[k] = v;
        }
        return;
      }
      if (cmd === "read_attachment") {
        if (a!.name === "gone.png") throw "This image is no longer on the Mac.";
        return `data:image/png;base64,${a!.name}`;
      }
    });
  });
  const kept = (key = "item") => renderHook(({ k }) => useImages({ current: null }, "p", k), { initialProps: { k: key } });

  test("a ready image is saved with its name and shown again on the next mount", async () => {
    const first = kept();
    await settle();
    act(() => first.result.current.add([png("cat.png")]));
    await settle();
    expect(state["draft-images:item"]).toEqual([{ name: "cat.png", path: "/att/saved-1.png" }]);
    first.unmount();

    const second = kept();
    await settle();
    expect(second.result.current.images).toEqual([{ id: expect.any(Number), name: "cat.png", path: "/att/saved-1.png", url: "data:image/png;base64,saved-1.png" }]);
    expect(second.result.current.ready).toBe(true);
    expect(second.result.current.uploading).toBe(false);
    expect(vi.mocked(invoke)).toHaveBeenCalledWith("read_attachment", { name: "saved-1.png" });
  });

  test("an image still uploading or not added is not saved", async () => {
    const { result } = kept();
    await settle();
    act(() => result.current.add([text()]));
    await settle();
    expect(state["draft-images:item"]).toBeUndefined();
  });

  test("clear drops the saved images, so the next mount starts empty", async () => {
    const first = kept();
    await settle();
    act(() => first.result.current.add([png("cat.png")]));
    await settle();
    act(() => first.result.current.clear());
    await settle();
    expect(state["draft-images:item"]).toBeUndefined();
    first.unmount();

    const second = kept();
    await settle();
    expect(second.result.current.images).toEqual([]);
  });

  test("clear with the hook unmounting in the same step still drops the saved images", async () => {
    state["draft-images:item"] = [{ name: "cat.png", path: "/att/saved-1.png" }];
    const first = kept();
    await settle();
    expect(first.result.current.images).toHaveLength(1);
    act(() => {
      first.result.current.clear();
      first.unmount();
    });
    await settle();
    expect(vi.mocked(invoke)).toHaveBeenCalledWith("save_project_state", { id: "p", state: { "draft-images:item": null } });

    const second = kept();
    await settle();
    expect(second.result.current.images).toEqual([]);
  });

  test("remove drops the image from the saved ones", async () => {
    const { result } = kept();
    await settle();
    act(() => result.current.add([png("a.png")]));
    await settle();
    act(() => result.current.add([png("b.png")]));
    await settle();
    act(() => result.current.remove(result.current.images[0].id));
    await settle();
    expect(state["draft-images:item"]).toEqual([{ name: "b.png", path: "/att/saved-2.png" }]);
  });

  test("a saved image no longer on the Mac shows why and is not sent or saved again", async () => {
    state["draft-images:item"] = [{ name: "old.png", path: "/att/gone.png" }];
    const { result } = kept();
    await settle();
    expect(result.current.images).toEqual([{ id: expect.any(Number), name: "old.png", error: "This image is no longer on the Mac." }]);
    expect(result.current.ready).toBe(false);
    expect(state["draft-images:item"]).toBeUndefined();
  });

  test("images added before the saved ones load are kept after them", async () => {
    state["draft-images:item"] = [{ name: "old.png", path: "/att/old.png" }];
    const { result } = kept();
    act(() => result.current.add([png("new.png")]));
    await settle();
    expect(result.current.images.map((i) => i.name)).toEqual(["old.png", "new.png"]);
    expect(state["draft-images:item"]).toEqual([
      { name: "old.png", path: "/att/old.png" },
      { name: "new.png", path: "/att/saved-1.png" },
    ]);
  });

  test("a new key shows that key's images, and leaves the old key's saved", async () => {
    state["draft-images:a"] = [{ name: "a.png", path: "/att/a.png" }];
    state["draft-images:b"] = [{ name: "b.png", path: "/att/b.png" }];
    const { result, rerender } = kept("a");
    await settle();
    expect(result.current.images.map((i) => i.name)).toEqual(["a.png"]);
    rerender({ k: "b" });
    await settle();
    expect(result.current.images.map((i) => i.name)).toEqual(["b.png"]);
    expect(state["draft-images:a"]).toEqual([{ name: "a.png", path: "/att/a.png" }]);
  });
});
