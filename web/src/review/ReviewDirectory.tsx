import { useEffect, useRef, useState } from "react";
import App from "../App";
import { bindSession, DirectoryContext, reviewPath, type ReviewInfo } from "@/lib/session";
import { ReviewManager } from "./ReviewManager";
import { connectReviews } from "@/lib/reviewFeed";
import { receiveNudge } from "@/lib/watch";

export function ReviewDirectory() {
  const [rows, setRows] = useState<ReviewInfo[] | null>(null);
  const [error, setError] = useState("");
  const [closed, setClosed] = useState(false);
  const identity = useRef<string | null>(null);
  const initialPath = useRef(location.pathname);
  useEffect(() => {
    return connectReviews((message) => {
      if (message.type === "error") { setError("Connection to Farol interrupted."); return; }
      if (message.type === "nudge") {
        const [id, kind] = JSON.parse(message.data);
        if (id === identity.current) receiveNudge(kind);
        return;
      }
      const reviews: ReviewInfo[] = JSON.parse(message.data);
      // Resolve once, even when a different worktree takes over this alias.
      if (identity.current === null && initialPath.current.startsWith("/r/")) {
        const row = reviews.find((r) => reviewPath(r) === initialPath.current);
        identity.current = row?.id ?? "";
        if (row) bindSession(row);
      }
      const current = reviews.find((r) => r.id === identity.current);
      if (current && location.pathname.startsWith("/r/") && location.pathname !== reviewPath(current)) {
        history.replaceState(history.state, "", reviewPath(current));
      }
      setError("");
      setRows(reviews);
    });
  }, []);

  async function close(row: ReviewInfo) {
    try {
      const result = await fetch(`/api/sessions/${row.id}`, { method: "DELETE" });
      if (!result.ok) throw new Error(await result.text());
      setRows((current) => current?.filter((r) => r.id !== row.id) ?? []);
      if (identity.current === row.id || rows?.length === 1) setClosed(true);
    } catch (e) {
      setError(String(e));
    }
  }

  const current = rows?.find((r) => r.id === identity.current);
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
          {closed ? "Review closed" : initialPath.current.startsWith("/r/") ? "Review" : "Open reviews"}
        </h1>
        {error && !closed && <p role="alert">{error}</p>}
        {!rows && !error && <p>Loading reviews…</p>}
        {rows && (initialPath.current.startsWith("/r/") || closed) && (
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
        {rows && !initialPath.current.startsWith("/r/") && !closed && (
          <ReviewManager rows={rows} close={close} />
        )}
      </div>
    </main>
  );
}
