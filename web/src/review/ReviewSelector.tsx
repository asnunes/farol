import { useContext, useRef, type ReactNode } from "react";
import { ChevronDown } from "lucide-react";
import { reviewPath } from "@/lib/session";
import { DirectoryContext } from "@/hooks/useReviewDirectory";

export function ReviewSelector({ children }: ReviewSelectorProps) {
  const rows = useContext(DirectoryContext);
  const menu = useRef<HTMLDetailsElement>(null);

  return (
    <details
      className="relative min-w-0"
      ref={menu}
      onBlur={(event) => {
        if (!event.currentTarget.contains(event.relatedTarget))
          event.currentTarget.open = false;
      }}
      onKeyDown={(event) => {
        if (event.key === "Escape" && menu.current) {
          menu.current.open = false;
          menu.current.querySelector("summary")?.focus();
        }
      }}
    >
      <summary
        className="flex cursor-pointer list-none items-center gap-2"
        aria-label="Switch review"
      >
        {children}
        <ChevronDown className="size-4 shrink-0" />
      </summary>
      <nav
        aria-label="Open reviews"
        className="absolute left-0 z-50 mt-2 min-w-56 max-w-[85vw] max-h-[70dvh] overflow-y-auto rounded-md border border-rule bg-surface p-1 shadow-lg"
      >
        {rows.map((r) => (
          <a
            key={r.id}
            href={reviewPath(r)}
            aria-current={
              location.pathname === reviewPath(r) ? "page" : undefined
            }
            className="block rounded px-3 py-2 hover:bg-sunken focus:bg-sunken aria-[current=page]:font-bold"
          >
            {r.repo} / {r.alias}
            <small className="block text-ink-muted">
              {r.branch} → {r.base}
              {!r.available && " · Unavailable"}
            </small>
          </a>
        ))}
        <a
          href="/"
          className="block border-t border-rule px-3 py-2 hover:bg-sunken"
        >
          Manage reviews…
        </a>
      </nav>
    </details>
  );
}

type ReviewSelectorProps = { children: ReactNode };
