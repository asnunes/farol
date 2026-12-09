import { createContext, useEffect, useRef, useState } from "react";
import { api } from "@/api";
import { bindSession, reviewPath, type ReviewInfo } from "@/lib/session";
import { connectReviews } from "@/lib/reviewFeed";
import { receiveNudge } from "@/lib/watch";

export function useReviewDirectory() {
  const [rows, setRows] = useState<ReviewInfo[] | null>(null);
  const [error, setError] = useState("");
  const [closed, setClosed] = useState(false);
  const identity = useRef<string | null>(null);
  const initialPath = useRef(location.pathname);

  useEffect(() => {
    let interrupted = false;

    return connectReviews((message) => {
      if (message.type === "error") {
        interrupted = true;
        setError("Connection to Farol interrupted. Reconnecting…");

        return;
      }
      if (message.type === "nudge") {
        const [id, kind, revision] = JSON.parse(message.data);

        if (id === identity.current) receiveNudge(kind, revision);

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

      if (
        current &&
        location.pathname.startsWith("/r/") &&
        location.pathname !== reviewPath(current)
      ) {
        history.replaceState(history.state, "", reviewPath(current));
      }
      if (interrupted && current?.available) receiveNudge("reconnected");
      interrupted = false;
      setError("");
      setRows(reviews);
    });
  }, []);

  async function close(row: ReviewInfo) {
    try {
      await api.closeReview(row.id);
      setRows((current) => current?.filter((r) => r.id !== row.id) ?? []);
      if (identity.current === row.id || rows?.length === 1) setClosed(true);
    } catch (e) {
      setError(String(e));
    }
  }

  const current = rows?.find((r) => r.id === identity.current);

  return {
    rows,
    error,
    closed,
    current,
    close,
    isReview: initialPath.current.startsWith("/r/"),
  };
}

export const DirectoryContext = createContext<ReviewInfo[]>([]);
