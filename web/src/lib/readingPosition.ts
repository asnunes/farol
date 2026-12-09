import { worktreeKey } from "./session";

export function readingPosition(): ReadingPosition | null {
  const key = worktreeKey();

  if (!key) return null;
  try {
    const saved = JSON.parse(
      sessionStorage.getItem(`farol:position:${key}`) ?? "null",
    );

    return typeof saved?.path === "string" && Number.isFinite(saved.offset)
      ? saved
      : null;
  } catch {
    return null;
  }
}

export function saveReadingPosition() {
  const pane = document.querySelector<HTMLElement>(".pane");
  const path = pane?.dataset.current;
  const key = worktreeKey();

  if (!pane || !path || !key) return;

  const file = pane.querySelector<HTMLElement>(
    `[data-path="${CSS.escape(path)}"]`,
  );

  if (!file) return;

  const offset =
    pane.getBoundingClientRect().top - file.getBoundingClientRect().top;

  try {
    sessionStorage.setItem(
      `farol:position:${key}`,
      JSON.stringify({ path, offset }),
    );
  } catch {
    /* Reading remains available when browser storage is disabled. */
  }
}

type ReadingPosition = { path: string; offset: number };
