import { useId, useState, type ReactNode } from "react";
import { ChevronRight, Folder, FolderOpen } from "lucide-react";
import { SeenProgress } from "./SeenProgress";

export function FilesDisclosure({
  title,
  label,
  seen,
  total,
  className,
  children,
}: FilesDisclosureProps) {
  const [open, setOpen] = useState(false);
  const id = useId();
  const Icon = open ? FolderOpen : Folder;

  return (
    <div className="files-disclosure">
      <div className="flex min-h-7 items-center justify-between gap-3">
        <button
          type="button"
          className="file-toggle flex min-h-7 min-w-0 items-center gap-2 text-left font-sans text-xs leading-4 text-ink-muted hover:text-ink"
          aria-label={label}
          aria-expanded={open}
          aria-controls={id}
          onClick={() => setOpen((value) => !value)}
        >
          <ChevronRight
            className={`size-3.5 shrink-0 ${open ? "rotate-90" : ""}`}
            aria-hidden="true"
          />
          <Icon className="size-3.5 shrink-0" aria-hidden="true" />
          <span>{title}</span>
        </button>
        <SeenProgress seen={seen} total={total} />
      </div>
      <details
        id={id}
        className={className}
        open={open}
        onToggle={(event) => setOpen(event.currentTarget.open)}
      >
        <summary hidden aria-hidden="true" tabIndex={-1}>
          {title}
        </summary>
        {children}
      </details>
    </div>
  );
}

type FilesDisclosureProps = {
  title: string;
  label: string;
  seen: number;
  total: number;
  className: string;
  children: ReactNode;
};
