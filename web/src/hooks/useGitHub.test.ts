import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { act, renderHook, waitFor } from "@/testing/queries";
import { useGitHub } from "./useGitHub";
import { api, type PullRequestView } from "@/api";
import { pull } from "@/review/diff/testing";

describe("the pull request's state", () => {
  beforeEach(() => {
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

  it("is asked again when the reader comes back from opening the pull request", async () => {
    // Opened on GitHub, in another tab: nothing local announces it, and
    // coming back is when the reader expects the page to know.
    const github = vi
      .spyOn(api, "github")
      .mockResolvedValueOnce(view("no-pull-request"))
      .mockResolvedValue(view("ready"));

    const { result } = renderHook(() => useGitHub(onError));

    await waitFor(() =>
      expect(result.current.pull?.connection).toBe("no-pull-request"),
    );

    leave();
    comeBack();

    await waitFor(() => expect(result.current.pull?.connection).toBe("ready"));
    expect(github).toHaveBeenCalledTimes(2);
  });

  it("shows a confirmed sync immediately without another lookup, even when no marks changed", async () => {
    const ready = { ...view("ready"), readsSynced: false };
    const github = vi.spyOn(api, "github").mockResolvedValue(ready);
    const synced = { number: 7, marked: 0, unmarked: 0 };
    let confirm!: () => void;

    vi.spyOn(api, "syncRead").mockImplementation(
      () =>
        new Promise((resolve) => {
          confirm = () => resolve(synced);
        }),
    );
    const { result } = renderHook(() => useGitHub(onError));

    await waitFor(() => expect(result.current.pull).toEqual(ready));

    let request!: ReturnType<typeof result.current.syncRead>;

    act(() => {
      request = result.current.syncRead();
    });
    await waitFor(() => expect(result.current.syncing).toBe(true));
    expect(result.current.pull?.readsSynced).toBe(false);
    await act(async () => {
      confirm();
      expect(await request).toEqual(synced);
    });

    await waitFor(() => {
      expect(result.current.syncing).toBe(false);
      expect(result.current.pull).toEqual({ ...ready, readsSynced: true });
    });
    expect(github).toHaveBeenCalledTimes(1);
  });

  it("keeps a late lookup from reverting a successful sync", async () => {
    const ready = { ...view("ready"), readsSynced: false };
    let finish!: () => void;

    const github = vi
      .spyOn(api, "github")
      .mockResolvedValueOnce(ready)
      .mockImplementationOnce(
        () =>
          new Promise((resolve) => {
            finish = () => resolve(ready);
          }),
      );

    vi.spyOn(api, "syncRead").mockResolvedValue({
      number: 7,
      marked: 2,
      unmarked: 1,
    });
    const { result } = renderHook(() => useGitHub(onError));

    await waitFor(() => expect(result.current.pull).toEqual(ready));
    act(() => {
      void result.current.reload();
    });
    await waitFor(() => expect(github).toHaveBeenCalledTimes(2));

    await act(async () => {
      await result.current.syncRead();
      finish();
    });
    await waitFor(() => expect(result.current.pull?.readsSynced).toBe(true));
    expect(github).toHaveBeenCalledTimes(2);
  });

  it("keeps asking after a push until the pull request shows the pushed commit", async () => {
    // GitHub moves the pull request a moment after the push: the first answer
    // still has the old commit, and stopping there left the push looking undone.
    const behind = {
      ...view("ready"),
      drift: { kind: "unpushed" as const, commits: 1 },
    };

    vi.spyOn(api, "pushBranch").mockResolvedValue(undefined);

    const github = vi
      .spyOn(api, "github")
      .mockResolvedValueOnce(behind)
      .mockResolvedValueOnce(behind)
      .mockResolvedValue(view("ready"));

    const { result } = renderHook(() => useGitHub(onError));

    await waitFor(() => expect(result.current.pull?.drift).not.toBeNull());

    await act(() => result.current.push());

    await waitFor(() => expect(result.current.pull?.drift).toBeNull());
    expect(github).toHaveBeenCalledTimes(3);
  });

  it("is not asked again on every return once nothing is missing", async () => {
    const github = vi.spyOn(api, "github").mockResolvedValue(view("ready"));
    const { result } = renderHook(() => useGitHub(onError));

    await waitFor(() => expect(result.current.pull?.connection).toBe("ready"));

    leave();
    comeBack();

    expect(github).toHaveBeenCalledTimes(1);
  });
});

const onError = () => {};

function leave() {
  act(() => {
    Object.defineProperty(document, "visibilityState", {
      value: "hidden",
      configurable: true,
    });
    document.dispatchEvent(new Event("visibilitychange", { bubbles: true }));
  });
}

function comeBack() {
  act(() => {
    Object.defineProperty(document, "visibilityState", {
      value: "visible",
      configurable: true,
    });
    document.dispatchEvent(new Event("visibilitychange", { bubbles: true }));
  });
}

function view(connection: PullRequestView["connection"]): PullRequestView {
  const open = connection === "ready";

  return pull({
    connection,
    number: open ? 7 : null,
    author: open ? "alice" : null,
    url: open ? "https://github.com/o/r/pull/7" : null,
    mode: {
      mode: "peer",
      reason: "chosen by you",
      allowsPending: true,
      revision: "peer-v1",
    },
  });
}
