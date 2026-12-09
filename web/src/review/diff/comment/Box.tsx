import type { CommentAction } from "@/hooks/useComments";
import { RecipientMenu } from "@/review/RecipientMenu";
import type { Recipient } from "@/wire/Recipient";
import { HarnessMark } from "@/components/HarnessMark";
import { useEffect, useId, useRef, useState } from "react";
import { Button } from "@/components/ui/button";
import { LoadingButton } from "@/components/ui/loading-button";
import { Textarea } from "@/components/ui/textarea";

/** Where a comment gets written: a plain box under the lines it is about.
 *
 * Markdown goes in as it is typed and is rendered only once it is saved. A
 * preview tab would double the surface for something most comments never use —
 * a sentence and a question mark.
 *
 * The line the box already printed is its label rather than a caption beside
 * it. A box whose only name was its placeholder had no name at all once a word
 * was typed into it, and the placeholder is where the keys live, which is a
 * description of how to use the box and not a name for it. */
export function Box({
  active,
  label,
  onSave,
  onCancel,
  agent,
  onSaveAndSend,
  onAddAsPending,
}: BoxProps) {
  const field = useId();
  const keys = useId();
  const [text, setText] = useState("");
  const saving = active !== null;
  const box = useRef<HTMLTextAreaElement>(null);

  // The box opens because the reader asked for it, so it opens ready to type —
  // and hands focus back to the control it was opened from when it goes.
  // Saving and cancelling both end here, and both used to leave the keyboard
  // on BODY, at the top of the review, a page away from the line just read.
  //
  // Without scrolling to it. A box opened by dragging line numbers takes over
  // from whatever last held focus, which can be a button a screen away; moving
  // the page there on save threw the reader off the line they had just
  // commented on.
  useEffect(() => {
    const opener = document.activeElement as HTMLElement | null;

    box.current?.focus();

    return () => {
      if (opener?.isConnected) opener.focus({ preventScroll: true });
    };
  }, []);

  const keysText = keysFor(agent, onAddAsPending !== undefined);

  async function save(action: CommentAction, ...to: [Recipient?]) {
    if (!text.trim() || saving) return;
    if (action === "send") await onSaveAndSend(text, ...to);
    else if (action === "pending") await onAddAsPending?.(text);
    else await onSave(text);
  }

  return (
    // `relative` for the description below: `sr-only` is absolute with no
    // offsets, so it lands at its static position inside the nearest positioned
    // ancestor. With none, that is the page — and a box opened far down a
    // scrolled pane hung a one-pixel span hundreds of pixels past the bottom of
    // the screen, which the page then grew a scrollbar for.
    <div className="commentbox commented relative border-b border-comment-rule bg-comment-bg py-3 pr-4 pl-8 md:pr-6 md:pl-16">
      <label
        htmlFor={field}
        className="lbl mb-1.5 block font-mono text-xs text-comment-ink"
      >
        {label}
      </label>

      <Textarea
        ref={box}
        id={field}
        aria-describedby={keys}
        className="resize-y border-rule-strong bg-surface font-sans text-sm text-ink"
        rows={3}
        placeholder="Write a question or feedback about this change."
        value={text}
        disabled={saving}
        onChange={(e) => setText(e.target.value)}
        onKeyDown={(e) => {
          // Enter alone has to stay a newline: this is prose, and a comment
          // worth writing usually runs to a second line.
          if (e.key === "Enter" && (e.metaKey || e.ctrlKey)) {
            e.preventDefault();
            // The plain shortcut does what the highlighted button does. The
            // shifted one adds a pending comment in a peer review, and saves
            // alone everywhere else.
            if (!e.shiftKey) void save(agent ? "send" : "comment");
            else void save(onAddAsPending ? "pending" : "comment");
          }
          if (e.key === "Escape") {
            e.preventDefault();
            onCancel();
          }
        }}
      />
      {/* The same sentence the placeholder shows, read out as the box's
          description instead of as its name — and still there once the box has
          something in it and the placeholder has gone. */}
      <span id={keys} className="sr-only">
        {keysText}
      </span>

      {/* With a session connected, asking is the point, so it is the button
          that stands out and comes first; saving alone is the quieter one. */}
      <div className="mt-2 flex flex-wrap gap-2">
        <LoadingButton
          size="xs"
          variant={agent ? "outline" : "default"}
          className={
            agent ? "" : "bg-comment-ink text-surface hover:bg-comment-ink/90"
          }
          loading={active === "comment"}
          loadingLabel="Saving…"
          disabled={!text.trim() || saving}
          onClick={() => void save("comment")}
        >
          Save locally
        </LoadingButton>
        {onAddAsPending && (
          <LoadingButton
            size="xs"
            variant="outline"
            title="Start the thread with these words as its comment for the pull request"
            loading={active === "pending"}
            loadingLabel="Adding…"
            disabled={!text.trim() || saving}
            onClick={() => void save("pending")}
          >
            Add as pending comment
          </LoadingButton>
        )}
        <Button
          size="xs"
          variant="ghost"
          className="text-ink-muted"
          onClick={onCancel}
        >
          Cancel
        </Button>
        <span className="agent-split agent-split-primary ml-auto inline-flex items-center empty:hidden">
          {agent && (
            <LoadingButton
              size="xs"
              className="bg-comment-ink text-surface hover:bg-comment-ink/90"
              title={`Send this message to ${agent}`}
              loading={active === "send"}
              loadingLabel="Sending…"
              disabled={!text.trim() || saving}
              onClick={() => void save("send")}
            >
              Send to{" "}
              <span aria-hidden="true">
                <HarnessMark harness={agent} className="text-current" />
              </span>{" "}
              {agent}
            </LoadingButton>
          )}
          <RecipientMenu
            label="Send"
            standalone={!agent}
            disabled={!text.trim() || saving}
            onChoose={(to) => void save("send", to)}
          />
        </span>
      </div>
      <p
        className="hint mt-1.5 font-sans text-xs text-faint"
        aria-hidden="true"
      >
        {keysText}
      </p>
    </div>
  );
}

/** What the box is for, in the words the finished comment will carry — the
 * span first and the side after it, which is how `span` writes one everywhere
 * else. Worded the other way round from the `+` in the gutter on purpose: the
 * two sit on the same line while the box is open, and one name over both would
 * leave nothing to tell the control apart from the box it opened. */

/** How the box is worked, which is a description of it and never its name. */
function keysFor(agent: string | null, pending: boolean): string {
  const main = agent ? `⌘↵ sends to ${agent}` : "⌘↵ saves";

  const shifted = pending
    ? "⇧⌘↵ adds as pending comment"
    : agent
      ? "⇧⌘↵ only saves"
      : null;

  return `Markdown. ${[main, shifted, "esc closes."].filter(Boolean).join(" · ")}`;
}

type BoxProps = {
  active: CommentAction | null;
  /** What the box is writing about, which is also its name: the lines, or
   * the lens or block. */
  label: string;
  onSave: (body: string) => Promise<void>;
  onCancel: () => void;
  /** The harness a send reaches, or null — and then there is only Comment. */
  agent: string | null;
  onSaveAndSend: (body: string, recipient?: Recipient) => Promise<void>;
  /** Offered in a peer review: the thread starts with its pending comment. */
  onAddAsPending?: (body: string) => Promise<void>;
};
