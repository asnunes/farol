import { Box } from "./Box";
import { threadOn } from "./quoted";
import { Comment } from "./Comment";
import { Loose } from "./Loose";
import { commentsAt, numberOn } from "../line";
import type { Anchor, Commentary } from "../line";

/** Everything hanging off one row: the threads already started there, and the
 * box if the reader is starting one now.
 *
 * Two threads on the same line are two questions rather than one conversation.
 * What this gathers is what is attached to a line, which is why the empty box
 * belongs in it too.
 *
 * Both layouts show the same thing under the same line, so both draw it from
 * here rather than each assembling it from the parts. What differs is only what
 * they hand in: split view gives the row's two columns, unified gives the one
 * line standing for both sides. */
export function AtLine({ at, commentary }: AtLineProps) {
  const { path, comments, actions, select } = commentary;
  const here = commentsAt(comments, at);

  const loose = actions
    .looseOn(path)
    .filter(
      ({ lines }) => lines && numberOn(at[lines.side], lines.side) === lines.to,
    );

  // The box sits where the finished comment will: under the last line of the
  // span, on the side it was dragged on, which is where the reader stopped
  // reading to write it.
  const span = select.composing;

  const writing =
    span !== null && numberOn(at[span.side], span.side) === span.to;

  if (here.length === 0 && loose.length === 0 && !writing) return null;

  return (
    <>
      {here.map((comment) => (
        <Comment key={comment.id} comment={comment} actions={actions} />
      ))}
      {loose.map((one) => (
        <Loose key={one.id} one={one} actions={actions} />
      ))}
      {writing && (
        <Box
          active={actions.composing({ path, ...span })}
          label={threadOn(span)}
          onSave={async (body, ...to) => {
            if (await actions.add({ path, ...span }, body, ...to))
              select.close();
          }}
          agent={actions.agent}
          onSaveAndSend={async (body, ...to) => {
            await actions.addAndSend(
              { path, ...span },
              body,
              select.close,
              ...to,
            );
          }}
          onAddAsPending={
            actions.pendingOffered
              ? async (body, ...to) => {
                  await actions.addAsPending(
                    { path, ...span },
                    body,
                    select.close,
                    ...to,
                  );
                }
              : undefined
          }
          onCancel={select.close}
        />
      )}
    </>
  );
}

type AtLineProps = { at: Anchor; commentary: Commentary };
