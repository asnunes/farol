import { useCallback, useRef } from "react";
import { useSettingsRoute } from "@/hooks/useSettingsRoute";
import { useTheme } from "@/hooks/useTheme";
import { reviewPath, type ReviewInfo } from "@/lib/session";
import { SettingsPage } from "./settings/SettingsPage";

export function ReviewManager({ rows, close }: ReviewManagerProps) {
  useTheme();
  const guard = useRef(() => true);
  const settings = useSettingsRoute(useCallback(() => guard.current(), []));

  return (
    <>
      {rows.map((row) => (
        <article
          key={row.id}
          className="flex items-center justify-between gap-4 border-b border-rule py-4"
        >
          <div className="min-w-0">
            <a className="font-semibold underline" href={reviewPath(row)}>
              {row.repo} / {row.alias}
            </a>
            <p>
              {row.branch} → {row.base}
              {!row.available && " · Unavailable"}
            </p>
            <p className="break-all font-mono text-xs text-ink-muted">
              {row.root}
            </p>
            <a
              className="text-xs underline"
              href={`/r/${row.repo}/w/${row.key}`}
            >
              Worktree link
            </a>
          </div>
          <button
            className="shrink-0 rounded border border-rule p-2"
            onClick={() => close(row)}
          >
            End review
          </button>
        </article>
      ))}
      {rows.length === 0 && <p>No open reviews.</p>}
      <button
        className="my-4 underline"
        onClick={() => settings.open("general")}
      >
        Settings
      </button>
      {settings.section && (
        <SettingsPage
          section={settings.section}
          onSection={settings.open}
          onClose={settings.close}
          guard={guard}
        />
      )}
    </>
  );
}

type ReviewManagerProps = {
  rows: ReviewInfo[];
  close: (row: ReviewInfo) => void;
};
