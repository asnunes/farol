import { afterEach, beforeEach, expect, it, vi } from "vitest";
import { act, renderHook, waitFor } from "@/testing/queries";
import { useReview } from "./useReview";
import { api } from "@/api";
import { useGitHub } from "./useGitHub";
import { pull, review as reviewOf } from "@/review/diff/testing";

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
  const review = reviewOf([]);
  vi.spyOn(api, "review").mockResolvedValue(review);
  vi.spyOn(api, "setViewed").mockRejectedValue(new Error("the store is unreadable"));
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
  vi.spyOn(api, "review").mockResolvedValue(reviewOf([]));
  vi.spyOn(api, "setViewed").mockResolvedValue(undefined);
  let finish!: (value: ReturnType<typeof pull>) => void;
  const github = vi.spyOn(api, "github")
    .mockReturnValueOnce(new Promise(resolve => { finish = resolve; }))
    .mockResolvedValue(pull({ connection: "ready", readsSynced: false }));
  const onError = vi.fn();
  const { result } = renderHook(() => ({ review: useReview(onError), github: useGitHub(onError) }));
  await waitFor(() => expect(result.current.review.review).not.toBeNull());

  await act(async () => {
    await result.current.review.toggleViewed("a.rs", true);
    finish(pull({ connection: "ready", readsSynced: true }));
  });

  await waitFor(() => expect(result.current.github.pull?.readsSynced).toBe(false));
  expect(github).toHaveBeenCalledTimes(2);
});

it("keeps local read marks local when there is no remote", async () => {
  vi.spyOn(api, "review").mockResolvedValue(reviewOf([]));
  vi.spyOn(api, "setViewed").mockResolvedValue(undefined);
  const github = vi.spyOn(api, "github").mockResolvedValue(pull({ connection: "no-remote" }));
  const onError = vi.fn();
  const { result } = renderHook(() => ({ review: useReview(onError), github: useGitHub(onError) }));
  await waitFor(() => expect(result.current.github.pull?.connection).toBe("no-remote"));

  await act(() => result.current.review.toggleViewed("a.rs", true));

  expect(github).toHaveBeenCalledTimes(1);
});

it("keeps the current review and reports a failed refresh", async () => {
  const initial = reviewOf([]);
  vi.spyOn(api, "review").mockResolvedValueOnce(initial).mockRejectedValue(new Error("map unavailable"));
  const onError = vi.fn();
  const { result } = renderHook(() => useReview(onError));
  await waitFor(() => expect(result.current.review).toEqual(initial));

  await act(() => result.current.refresh());

  await waitFor(() => expect(onError).toHaveBeenCalledWith("map unavailable"));
  expect(result.current.review).toEqual(initial);
  expect(result.current.generation).toBe(0);
  expect(result.current.error).toBeNull();
});
