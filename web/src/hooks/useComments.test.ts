import { beforeEach, afterEach, describe, expect, it, vi } from "vitest";
import { act, renderHook, waitFor } from "@/testing/queries";
import { useComments } from "./useComments";
import { api } from "@/api";
import type { CommentView } from "@/api";

describe("a file's comments", () => {
  beforeEach(() => {
    // The hook subscribes on mount; without a stub jsdom throws.
    vi.stubGlobal(
      "EventSource",
      class {
        addEventListener() {}
        removeEventListener() {}
        close() {}
      },
    );
  });

  afterEach(() => {
    vi.unstubAllGlobals();
    vi.restoreAllMocks();
  });

  it("are looked up under their path, not filtered out of a flat list", async () => {
    const on = await loaded({
      "src/a.rs": [comment("1"), comment("3")],
      "src/b.rs": [comment("2")],
    });

    expect(on("src/a.rs").map((c) => c.id)).toEqual(["1", "3"]);
    expect(on("src/b.rs").map((c) => c.id)).toEqual(["2"]);
  });

  it("hand back the same empty list every time for a file with none", async () => {
    // A fresh array per render would remount every row that has no comment.
    const on = await loaded({ "src/a.rs": [comment("1")] });

    expect(on("src/quiet.rs")).toHaveLength(0);
    expect(on("src/quiet.rs")).toBe(on("src/other.rs"));
  });

  it("shows the saved thread even when sending it to the agent fails", async () => {
    const saved = comment("1");
    const empty = { files: {}, lenses: {}, blocks: {}, drifted: [], unreadable: [], recipients:[], actionAgents: {}, agent: null };
    vi.spyOn(api, "comments").mockResolvedValueOnce(empty)
      .mockResolvedValue({ ...empty, files: { "src/a.rs": [saved] } });
    vi.spyOn(api, "addComment").mockResolvedValue(saved);
    const onSaved = vi.fn();
    vi.spyOn(api, "sendComment").mockImplementation(async () => {
      expect(onSaved).toHaveBeenCalledOnce();
      throw new Error("agent unavailable");
    });
    const onError = vi.fn();
    const { result } = renderHook(() => useComments(onError));
    await waitFor(() => expect(result.current.loaded).toBe(true));

    await act(async () => {
      expect(await result.current.addAndSend({ path: "src/a.rs", side: "new", from: 1, to: 1 }, "why?", onSaved)).toBe(false);
    });

    expect(onError).toHaveBeenCalledWith("agent unavailable");
    await waitFor(() => expect(result.current.on("src/a.rs")).toEqual([saved]));
  });

  async function loaded(files: Record<string, CommentView[]>) {
    vi.spyOn(api, "comments").mockResolvedValue({ files, lenses: {}, blocks: {}, drifted: [], unreadable: [], recipients:[], actionAgents: {}, agent: null });
    const onError = vi.fn();
    const { result } = renderHook(() => useComments(onError));
    const first = Object.keys(files)[0];
    await waitFor(() => expect(result.current.on(first)).not.toHaveLength(0));
    return result.current.on;
  }

  function comment(id: string): CommentView {
    return { id, about: { kind: "lines", path: "src/a.rs", side: "new", from: 1, to: 1 }, at: "src/a.rs:1", body: "why?", pending: null, replies: [], waiting: null };
  }
});
