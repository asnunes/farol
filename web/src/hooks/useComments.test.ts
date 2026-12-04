import { beforeEach, afterEach, describe, expect, it, vi } from "vitest";
import { act, renderHook, waitFor } from "@/testing/queries";
import { useComments } from "./useComments";
import { api } from "@/api";
import { useGitHub } from "./useGitHub";
import { receiveNudge } from "@/lib/watch";
import { pull } from "@/review/diff/testing";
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

  it("reads GitHub when an agent attaches a pending comment to an existing thread", async () => {
    const thread = comment("1");
    const empty = { files: { "src/a.rs": [thread] }, lenses: {}, blocks: {}, drifted: [], unreadable: [], recipients: [], actionAgents: {}, agent: null };
    const list = vi.spyOn(api, "comments").mockResolvedValue(empty);
    const github = vi.spyOn(api, "github").mockResolvedValue(pull());
    const { result } = renderHook(() => {
      const github = useGitHub(vi.fn());
      return useComments(vi.fn(), 0, github);
    });
    await waitFor(() => expect(result.current.loaded).toBe(true));
    list.mockResolvedValue({ ...empty, files: { "src/a.rs": [{ ...thread, pending: { id: "remote-1", by: "agent", name: "Codex" } }] } });
    await act(async () => receiveNudge("comments"));
    await waitFor(() => expect(github).toHaveBeenCalledTimes(2));
  });

  it("shows a saved reply on its drifted thread without waiting for a list read", async () => {
    const thread = comment("1");
    const reply = { ...thread, replies: [{ from: "reviewer" as const, name: "you", at: "100", body: "New reply" }] };
    const list = vi.spyOn(api, "comments").mockResolvedValue({
      files: {}, blocks: {}, lenses: {}, drifted: [thread], unreadable: [], agent: null, recipients: [], actionAgents: {},
    });
    vi.spyOn(api, "replyComment").mockResolvedValue(reply);
    const { result } = renderHook(() => useComments(vi.fn()));
    await waitFor(() => expect(result.current.loaded).toBe(true));
    await act(async () => { expect(await result.current.reply(thread.id, "New reply", false)).toBe(true); });
    await waitFor(() => expect(result.current.drifted).toEqual([reply]));
    expect(result.current.on("src/a.rs")).toEqual([]);
    expect(list).toHaveBeenCalledTimes(1);
  });

  it("keeps the confirmed thread visible while an older list is being replaced", async () => {
    const saved = comment("2");
    const prior = comment("1");
    const empty = { files: {}, lenses: {}, blocks: {}, drifted: [], unreadable: [], recipients: [], actionAgents: {}, agent: null };
    let finishOld!: () => void;
    let finishFresh!: () => void;
    const list = vi.spyOn(api, "comments")
      .mockImplementationOnce(() => new Promise(resolve => { finishOld = () => resolve(empty); }))
      .mockImplementationOnce(() => new Promise(resolve => {
        finishFresh = () => resolve({ ...empty, files: { "src/a.rs": [prior, saved] } });
      }));
    vi.spyOn(api, "addComment").mockResolvedValue(saved);
    const { result } = renderHook(() => useComments(vi.fn()));
    await waitFor(() => expect(list).toHaveBeenCalledTimes(1));
    await act(async () => { expect(await result.current.add({ path: "src/a.rs", side: "new", from: 1, to: 1 }, "why?")).toBe(true); });
    await waitFor(() => expect(result.current.on("src/a.rs")).toEqual([saved]));
    await act(async () => finishOld());
    expect(result.current.on("src/a.rs")).toEqual([saved]);
    await act(async () => finishFresh());
    await waitFor(() => expect(result.current.on("src/a.rs")).toEqual([prior, saved]));
  });

  it("keeps the local comment when attaching it to the pull request fails", async () => {
    const saved = comment("1");
    const empty = { files: {}, lenses: {}, blocks: {}, drifted: [], unreadable: [], recipients: [], actionAgents: {}, agent: null };
    vi.spyOn(api, "comments").mockResolvedValueOnce(empty)
      .mockResolvedValue({ ...empty, files: { "src/a.rs": [saved] } });
    const create = vi.spyOn(api, "addComment").mockResolvedValue(saved);
    let refuse!: (error: Error) => void;
    vi.spyOn(api, "writePending").mockImplementation(() => new Promise((_, reject) => { refuse = reject; }));
    const onError = vi.fn();
    const { result } = renderHook(() => useComments(onError));
    await waitFor(() => expect(result.current.loaded).toBe(true));
    const onSaved = vi.fn();
    let attached!: Promise<boolean>;
    act(() => {
      attached = result.current.addAsPending({ path: "src/a.rs", side: "new", from: 1, to: 1 }, saved.body, onSaved);
    });
    await waitFor(() => expect(result.current.on("src/a.rs")).toEqual([saved]));
    expect(onSaved).toHaveBeenCalledOnce();
    await act(async () => {
      refuse(new Error("GitHub unavailable"));
      expect(await attached).toBe(false);
    });
    expect(onError).toHaveBeenCalledWith("GitHub unavailable");
    expect(result.current.on("src/a.rs")).toEqual([saved]);
    expect(create).toHaveBeenCalledOnce();
  });

  it("ignores a second send of the same thread while allowing another thread to send", async () => {
    const empty = { files: {}, lenses: {}, blocks: {}, drifted: [], unreadable: [], recipients: [], actionAgents: {}, agent: "Codex" };
    vi.spyOn(api, "comments").mockResolvedValue(empty);
    let finish!: () => void;
    const pending = new Promise<void>(resolve => { finish = resolve; });
    const send = vi.spyOn(api, "sendComment").mockReturnValue(pending);
    const { result } = renderHook(() => useComments(vi.fn()));
    await waitFor(() => expect(result.current.loaded).toBe(true));

    await act(async () => {
      void result.current.send("first");
      expect(await result.current.send("first")).toBe(false);
      void result.current.send("second");
    });
    await waitFor(() => expect(result.current.isSending("first")).toBe(true));
    expect(send.mock.calls).toEqual([["first"], ["second"]]);
    await act(async () => finish());
    await waitFor(() => expect(result.current.isSending("first")).toBe(false));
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
