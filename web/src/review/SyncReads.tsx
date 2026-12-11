import { RefreshCw } from "lucide-react";
import { LoadingButton } from "@/components/ui/loading-button";
import { cn } from "@/lib/utils";
import type { SyncedView } from "@/api";

/** Make the pull request's read marks say what the ones here say.
 *
 * What it did is told by the caller, over the review, and not beside the
 * button: words appearing here pushed the bar about and then took it back. A
 * refusal goes where every other one does. */
export function SyncReads({
  onSync,
  onSynced,
  busy,
  blocked,
  synced,
}: SyncReadsProps) {
  async function sync() {
    const synced = await onSync();

    if (synced) onSynced(described(synced));
  }

  return (
    <LoadingButton
      variant="ghost"
      size="icon-xs"
      className={cn(
        "sync-reads relative text-faint hover:bg-sunken hover:text-ink",
        synced === true && "text-add-ink",
      )}
      data-synced={synced === null ? undefined : String(synced)}
      aria-label={`Sync read marks to GitHub${said(synced)}`}
      title={
        blocked
          ? "The pull request is not at the commit you read: the mark beside this says why"
          : `Sync read marks to GitHub${said(synced)}`
      }
      loading={busy}
      disabled={blocked}
      onClick={() => void sync()}
    >
      <RefreshCw className="size-3.5" aria-hidden="true" />
      {/* A dot for what is still to send, the way an unsaved file says it:
          green when there is nothing to send, quiet when nobody could ask. */}
      {synced === false && (
        <span
          className="absolute top-0 right-0 size-1.5 rounded-full bg-highlight"
          aria-hidden="true"
        />
      )}
    </LoadingButton>
  );
}

/** Whether the marks are already there, as the button's name ends. */
function said(synced: boolean | null): string {
  if (synced === null) return "";

  return synced ? " (in sync)" : " (not in sync)";
}

/** What the sync did, in the fewest words that say it. */
function described(synced: SyncedView): string {
  const parts = [`${synced.marked} marked`];

  if (synced.unmarked > 0) parts.push(`${synced.unmarked} unmarked`);

  return `Read marks synced: ${parts.join(", ")} on #${synced.number}`;
}

type SyncReadsProps = {
  busy: boolean;
  /** What the sync did, or null when it did not happen. */
  onSync: () => Promise<SyncedView | null>;
  /** Say what it did, somewhere that does not move the bar. */
  onSynced: (said: string) => void;
  /** The pull request shows another commit, so there is nothing true to send. */
  blocked: boolean;
  /** Whether GitHub already shows what was read here; null when unknown. */
  synced: boolean | null;
};
