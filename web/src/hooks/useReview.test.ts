import { afterEach, beforeEach, expect, it, vi } from "vitest";
import { act, renderHook, waitFor } from "@/testing/queries";
import { receiveNudge } from "@/lib/watch";
import { useReview } from "./useReview";
import { api } from "@/api";
import { useGitHub } from "./useGitHub";
import {
  block,
  file,
  lens,
  pull,
  review as reviewOf,
} from "@/review/diff/testing";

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

it("says a mark that did not take, and answers false instead of throwing", async () => {
  // Thrown, the failure went nowhere: the page only `void`s the call.
  const review = reviewOf([block("core", ["a.rs"])]);

  vi.spyOn(api, "review").mockResolvedValue(review);
  vi.spyOn(api, "setViewed").mockRejectedValue(
    new Error("the store is unreadable"),
  );
  const onError = vi.fn();
  const { result } = renderHook(() => useReview(onError));

  await waitFor(() => expect(result.current.review).not.toBeNull());

  let took: boolean | undefined;

  await act(async () => {
    took = await result.current.toggleViewed("a.rs", true);
  });

  expect(took).toBe(false);
  expect(onError).toHaveBeenCalledWith("the store is unreadable");
});

it("refreshes the GitHub read indicator when a local mark changes during the initial lookup", async () => {
  vi.spyOn(api, "review").mockResolvedValue(
    reviewOf([block("core", ["a.rs"])]),
  );
  vi.spyOn(api, "setViewed").mockResolvedValue(
    reviewOf([block("core", ["a.rs"])]),
  );
  let finish!: (value: ReturnType<typeof pull>) => void;

  const github = vi
    .spyOn(api, "github")
    .mockReturnValueOnce(
      new Promise((resolve) => {
        finish = resolve;
      }),
    )
    .mockResolvedValue(pull({ connection: "ready", readsSynced: false }));

  const onError = vi.fn();

  const { result } = renderHook(() => ({
    review: useReview(onError),
    github: useGitHub(onError),
  }));

  await waitFor(() => expect(result.current.review.review).not.toBeNull());

  await act(async () => {
    await result.current.review.toggleViewed("a.rs", true);
    finish(pull({ connection: "ready", readsSynced: true }));
  });

  await waitFor(() =>
    expect(result.current.github.pull?.readsSynced).toBe(false),
  );
  expect(github).toHaveBeenCalledTimes(2);
});

it("keeps local read marks local when there is no remote", async () => {
  vi.spyOn(api, "review").mockResolvedValue(
    reviewOf([block("core", ["a.rs"])]),
  );
  vi.spyOn(api, "setViewed").mockResolvedValue(
    reviewOf([block("core", ["a.rs"])]),
  );

  const github = vi
    .spyOn(api, "github")
    .mockResolvedValue(pull({ connection: "no-remote" }));

  const onError = vi.fn();

  const { result } = renderHook(() => ({
    review: useReview(onError),
    github: useGitHub(onError),
  }));

  await waitFor(() =>
    expect(result.current.github.pull?.connection).toBe("no-remote"),
  );

  await act(() => result.current.review.toggleViewed("a.rs", true));

  expect(github).toHaveBeenCalledTimes(1);
});

it("keeps the current review and reports a failed refresh", async () => {
  const initial = reviewOf([]);

  vi.spyOn(api, "review")
    .mockResolvedValueOnce(initial)
    .mockRejectedValue(new Error("map unavailable"));
  const onError = vi.fn();
  const { result } = renderHook(() => useReview(onError));

  await waitFor(() => expect(result.current.review).toEqual(initial));

  await act(() => result.current.refresh());

  await waitFor(() => expect(onError).toHaveBeenCalledWith("map unavailable"));
  expect(result.current.review).toEqual(initial);
  expect(result.current.generation).toBe(0);
  expect(result.current.error).toBeNull();
});

it("shows both marks immediately, ignores repeat gestures and only rolls back the refused file", async () => {
  const a = file({ path: "a.rs" });
  const b = file({ path: "b.rs" });
  const snapshot = reviewOf([block("code", [a, b])]);

  vi.spyOn(api, "review")
    .mockResolvedValueOnce(snapshot)
    .mockResolvedValue(reviewOf([block("code", [a, { ...b, viewed: true }])]));
  const first = deferredSave();
  const second = deferredSave();

  const save = vi
    .spyOn(api, "setViewed")
    .mockReturnValueOnce(first.promise.then(() => snapshot))
    .mockReturnValueOnce(
      second.promise.then(() =>
        reviewOf([block("code", [a, { ...b, viewed: true }])]),
      ),
    );

  const onError = vi.fn();
  const { result } = renderHook(() => useReview(onError));

  await waitFor(() => expect(result.current.review).toEqual(snapshot));

  let repeat!: Promise<boolean>;

  act(() => {
    void result.current.toggleViewed(a.path, true);
    repeat = result.current.toggleViewed(a.path, false);
    void result.current.toggleViewed(b.path, true);
  });
  expect(await repeat).toBe(false);
  await waitFor(() =>
    expect(result.current.review?.blocks[0].files.every((f) => f.viewed)).toBe(
      true,
    ),
  );
  expect(result.current.review?.viewedFiles).toBe(2);
  expect(result.current.review?.blocks[0].viewedFiles).toBe(2);
  expect(result.current.review?.firstUnread).toBeNull();
  expect(save.mock.calls).toEqual([[a.path, true, a.contentVersion]]);

  await act(async () => first.reject(new Error("save refused")));
  await waitFor(() =>
    expect(result.current.review?.blocks[0].files[0].viewed).toBe(false),
  );
  expect(result.current.review?.viewedFiles).toBe(1);
  expect(result.current.review?.firstUnread).toBe(a.path);
  expect(result.current.review?.blocks[0].files.map((f) => f.viewed)).toEqual([
    false,
    true,
  ]);
  expect(save.mock.calls).toEqual([
    [a.path, true, a.contentVersion],
    [b.path, true, b.contentVersion],
  ]);
  expect(onError).toHaveBeenCalledWith("save refused");
  await act(async () => second.resolve());
});

it("shows a lens change while saving and restores its previous mark after a refusal", async () => {
  const summary = lens({ seen: true });
  const snapshot = reviewOf([], { lenses: [summary] });

  vi.spyOn(api, "review").mockResolvedValue(snapshot);
  const pending = deferredSave();

  const save = vi
    .spyOn(api, "seeLens")
    .mockReturnValue(pending.promise.then(() => snapshot));

  const { result } = renderHook(() => useReview());

  await waitFor(() => expect(result.current.review).toEqual(snapshot));
  act(() => {
    void result.current.toggleSeen(summary, false);
  });
  await waitFor(() =>
    expect(result.current.review?.lenses[0].seen).toBe(false),
  );
  expect(await result.current.toggleSeen(summary, true)).toBe(false);
  expect(save).toHaveBeenCalledTimes(1);
  await act(async () => pending.reject(new Error("save refused")));
  await waitFor(() => expect(result.current.review?.lenses[0].seen).toBe(true));
});

it("applies lens coverage from the write and reconciles a competing progress event", async () => {
  const summary = lens({
    target: { kind: "block", slug: "core" },
    key: "block:core:summary",
  });

  const initial = reviewOf([block("core", ["a.rs"], { lenses: [summary] })]);

  const confirmed = reviewOf(
    [
      block("core", [file({ path: "a.rs", viewed: true, covered: true })], {
        lenses: [{ ...summary, seen: true }],
      }),
    ],
    { progressRevision: "seen" },
  );

  const read = vi.spyOn(api, "review").mockResolvedValue(initial);
  let finish!: () => void;

  vi.spyOn(api, "seeLens").mockImplementation(
    () =>
      new Promise((resolve) => {
        finish = () => resolve(confirmed);
      }),
  );
  const { result } = renderHook(() => useReview());

  await waitFor(() => expect(result.current.review).toEqual(initial));
  act(() => {
    void result.current.toggleSeen(summary, true);
  });
  await waitFor(() => expect(finish).toBeTypeOf("function"));
  act(() => receiveNudge("progress", { key: "progress", value: "seen" }));
  await act(async () => finish());
  await waitFor(() => expect(result.current.review).toEqual(confirmed));
  expect(read).toHaveBeenCalledTimes(1);

  act(() => {
    void result.current.toggleSeen(summary, false);
  });
  await waitFor(() => expect(api.seeLens).toHaveBeenCalledTimes(2));
  act(() =>
    receiveNudge("progress", { key: "progress", value: "from-another-tab" }),
  );
  await act(async () => finish());
  await waitFor(() => expect(result.current.review).toEqual(initial));
  expect(read).toHaveBeenCalledTimes(2);
});

it("unmarks only files that depended on the lens and restores their counts on refusal", async () => {
  const summary = lens({
    id: "summary",
    key: "block:core:summary",
    target: { kind: "block", slug: "core" },
    seen: true,
  });

  const files = [
    file({
      path: "manual",
      viewed: true,
      directlyViewed: true,
      covered: true,
      missingBlockLenses: [],
    }),
    file({
      path: "by-lens",
      viewed: true,
      directlyViewed: false,
      covered: true,
      missingBlockLenses: [],
    }),
    file({ path: "focus", note: "Read the code" }),
    file({ path: "own", lenses: [lens()] }),
  ];

  const initial = reviewOf([block("core", files, { lenses: [summary] })]);

  vi.spyOn(api, "review").mockResolvedValue(initial);
  const save = deferredSave();

  vi.spyOn(api, "seeLens").mockReturnValue(save.promise.then(() => initial));
  const { result } = renderHook(() => useReview());

  await waitFor(() => expect(result.current.review).toEqual(initial));
  act(() => {
    void result.current.toggleSeen(summary, false);
  });
  await waitFor(() =>
    expect(result.current.review?.blocks[0].lenses[0].seen).toBe(false),
  );
  expect(result.current.review?.viewedFiles).toBe(1);
  expect(result.current.review?.blocks[0].files.map((f) => f.viewed)).toEqual([
    true,
    false,
    false,
    false,
  ]);
  await act(async () => save.reject(new Error("Save refused")));
  await waitFor(() => expect(result.current.review).toEqual(initial));
});

it("combines two pending block lenses and rolls back only the refused one", async () => {
  const target = { kind: "block" as const, slug: "core" };
  const summary = lens({ id: "summary", key: "block:core:summary", target });
  const risk = lens({ id: "risk", key: "block:core:risk", target });

  const files = [
    file({ path: "both", missingBlockLenses: ["summary", "risk"] }),
    file({ path: "focus" }),
  ];

  const initial = reviewOf([block("core", files, { lenses: [summary, risk] })]);

  const afterRisk = reviewOf([
    block(
      "core",
      [{ ...files[0], missingBlockLenses: ["summary"] }, files[1]],
      { lenses: [summary, { ...risk, seen: true }] },
    ),
  ]);

  vi.spyOn(api, "review").mockResolvedValue(initial);

  const first = deferredSave(),
    second = deferredSave();

  const save = vi
    .spyOn(api, "seeLens")
    .mockReturnValueOnce(first.promise.then(() => initial))
    .mockReturnValueOnce(second.promise.then(() => afterRisk));

  const { result } = renderHook(() => useReview());

  await waitFor(() => expect(result.current.review).toEqual(initial));
  act(() => {
    void result.current.toggleSeen(summary, true);
  });
  await waitFor(() =>
    expect(result.current.review?.blocks[0].lenses[0].seen).toBe(true),
  );
  expect(result.current.review?.blocks[0].files[0].missingBlockLenses).toEqual([
    "risk",
  ]);
  expect(result.current.review?.viewedFiles).toBe(0);
  act(() => {
    void result.current.toggleSeen(risk, true);
  });
  await waitFor(() =>
    expect(result.current.review?.blocks[0].lenses[1].seen).toBe(true),
  );
  expect(result.current.review?.viewedFiles).toBe(1);
  expect(save).toHaveBeenCalledTimes(1);
  await act(async () => first.reject(new Error("Save refused")));
  await waitFor(() =>
    expect(result.current.review?.blocks[0].lenses[0].seen).toBe(false),
  );
  expect(result.current.review?.blocks[0].files[0].missingBlockLenses).toEqual([
    "summary",
  ]);
  expect(result.current.review?.viewedFiles).toBe(0);
  await act(async () => second.resolve());
  await waitFor(() => expect(result.current.review).toEqual(afterRisk));
});

function deferredSave() {
  let resolve!: () => void;
  let reject!: (reason: Error) => void;

  const promise = new Promise<void>((done, fail) => {
    resolve = done;
    reject = fail;
  });

  return { promise, resolve, reject };
}
