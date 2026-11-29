import App from "../App";
import { DirectoryContext, useReviewDirectory } from "@/hooks/useReviewDirectory";
import { ReviewManager } from "./ReviewManager";

export function ReviewDirectory() {
  const { rows, error, closed, current, close, isReview } = useReviewDirectory();
  if (current?.available && !closed) {
    return (
      <DirectoryContext.Provider value={rows ?? []}>
        <App />
      </DirectoryContext.Provider>
    );
  }
  return (
    <main className="min-h-dvh bg-ground p-6 text-ink md:px-12">
      <div className="mx-auto max-w-3xl">
        <h1 className="mb-5 text-xl font-semibold">
          {closed ? "Review closed" : isReview ? "Review" : "Open reviews"}
        </h1>
        {error && !closed && <p role="alert">{error}</p>}
        {!rows && !error && <p>Loading reviews…</p>}
        {rows && (isReview || closed) && (
          <>
            {current && !closed ? (
              <>
                <h2>
                  {current.repo} / {current.alias} · Unavailable
                </h2>
                <p className="my-3">
                  The worktree at <code>{current.root}</code> is unavailable.
                </p>
                <button onClick={() => void close(current)}>End review</button>
              </>
            ) : (
              <p>
                Run <code>farol open</code> in the worktree to open its review.
              </p>
            )}
            {rows.length > 0 && (
              <a className="my-4 block underline" href="/">
                Manage reviews
              </a>
            )}
          </>
        )}
        {rows && !isReview && !closed && (
          <ReviewManager rows={rows} close={close} />
        )}
      </div>
    </main>
  );
}
