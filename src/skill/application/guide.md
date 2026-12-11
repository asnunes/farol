# Review with Farol

Farol turns a change into a guided walkthrough, carrying the implementation
context the diff does not. The author explains what changed, why the implementation
took this shape and the order in which a reviewer can understand the feature.
The reviewer reads that explanation, inspects relevant code and discusses it.

## When and why

Prepare the review when asked to review, explain or hand off a change. Update it
when code or relevant explanations change. In the implementing session, recover
the conversation's decisions, constraints, alternatives tried and abandoned,
corrections and deliberate omissions. With no session history, use the PR,
documentation and code, labeling inferences. Do not invent a remembered decision.
Write for someone arriving without the implementation conversation.

## Concepts

- A block groups one behavior or responsibility across files. A file belongs to
  one block. Order blocks by what the reader needs to understand first.
- A lens asks a configured question once per PR, block or file. Its answer is a
  connected explanation, not a concatenation of file summaries. A missing answer
  is unfinished work; an explicitly empty answer means the lens does not apply.
- A reference connects a passage to a file or a range of lines. A file reference
  opens the complete file separately. A line reference can be a link or an inline
  excerpt. Never insert a whole file diff into the prose.
- A highlight is a configured reason to draw attention to a reference. Its global
  prompt and the selecting lens's additional prompt both apply. The configuration
  fixes initial disclosure. Do not override it in a submission. An excerpt with
  no highlight starts collapsed.
- Marking a lens seen also marks the files it explains, including highlighted
  files. When every applicable block lens has been seen, the remaining block
  files are seen too. Opening files remains optional. Only the reader writes
  seen marks; writing or keeping an answer never grants reading progress.
- Discussion threads, line notes and pending GitHub comments have separate owners.
  A locally saved discussion is not a published PR comment. Sending to an agent
  uses an explicit recipient. Respect the self-review or peer-review mode.

## Writing the report

Every passage must help the reviewer understand the change, make a decision,
or safely skip another reading. Remove passages that do none of these. Explain
each fact once, where it helps most.

Start with one short paragraph that answers the configured question. Expand only
when a concrete decision, consequence or risk would otherwise be missed. Preserve
complete sentences and causal connections; reduce content through selection,
not compressed wording. Treat approximate line counts as a signal to edit,
never a target to fill. Follow the configured lens prompt’s sentence limits
without compressing the wording.

Keep each answer within its purpose:

- An overall explanation states the behavior change and why it matters. Leave
  implementation mechanics and local design decisions to the relevant blocks.
- A block explanation connects its behavior to the decision that matters there.
  Cite the decisive code instead of narrating every file or layer.
- A risk assessment names concrete failure modes and consequences. Passing-test
  inventories and implementation tours do not belong in it.
- When a findings question has no findings, say so in one sentence. Do not append
  an inventory of safeguards to justify that sentence.
- When evidence is requested, report concrete findings and material gaps that
  could affect a review decision. Describe the unsupported behavior or consequence.

Do not put workflow metadata in review prose: no commit hashes, passing-test
results or counts, CI status, lists of commands executed, or completed-work
checklists. Existing tools already expose that information. A failed check earns
space only when it reveals a concrete issue or leaves a material question open.

Do not move content from a disabled lens into another answer. Omit report
introductions, section inventories and commentary about having recovered session
context. Carry the relevant decision itself.

Keep necessary context self-contained. Hiding excess prose in folds does not
make it concise. Use the editor and reviewer loop below to check the complete
reader-facing draft before delivery.

Keep references within the connected explanation and place relevant excerpts
where they support it. A Highlight supplies a concrete reason to inspect code;
a supporting link stays discreet. The block context names its problem in one
sentence. Local details belong in file or line notes when they are needed there.

Each reference must show what its phrase claims. Start and end the range on the
lines that do it: not the enclosing declaration's head, not a window printed while
exploring, not a trailing blank line, comment or neighboring declaration. When a
sentence names two pieces of code, give each its own reference. The CLI only
checks that the lines exist; whether they prove the phrase is the author's check.

## Editor and reviewer loop

Before delivering new or rewritten explanations, use two agents: an editor and
an independent reviewer acting as the reader. The implementing agent may be the
editor. The reviewer's acceptance concerns the writing, not the implementation.

1. The editor prepares a complete draft grounded in the implementation and the
   available decisions.
2. Start the reviewer with fresh context. Give it the reader-facing draft,
   including headings, lens answers, Highlight reasons, the code each reference
   currently points to and optional file notes, together with the relevant lens
   prompts and the writing rules above. Do not provide the implementation
   conversation, plan or private explanations. The reviewer must not fill gaps by consulting hidden context.
3. The reviewer briefly states what it understood, then reports comprehension
   questions and writing-rule violations separately. Each objection quotes the
   passage and explains what was unclear or which rule was broken. It checks for
   missing concepts, unclear subjects or conditions, disconnected reasoning and
   truncated phrasing. For every linked phrase, it reads the referenced code and
   reports any excerpt that does not show what the phrase claims or that cites
   more or less than it. Optional stylistic suggestions stay separate.
4. The editor resolves the feedback in the draft itself. Answering the reviewer
   only in the agents' conversation does not fix the report. Establish missing
   facts from the implementation or ask the user; never invent an explanation to
   close a question.
5. The reviewer reads the revised draft again. Continue until no material
   comprehension question or writing-rule violation remains. Do not substitute
   a word quota or a fixed number of rounds for this acceptance.

Submit the accepted version, and open or hand over the review only after that
acceptance. If its meaning changes afterward, send the changed
text back to the reviewer in the context of the report. If an independent
reviewer is unavailable, tell the user this step could not be completed; do not
present self-review as independent acceptance.

## Runtime context

The definitions below are personal configuration, not repository facts. Gather
the repository, comparison base, HEAD, changed paths, map and current instructions
from the CLI. A review imported from another author uses that author's snapshot
of definitions; `lens pending` and `lens show` expose the applicable instructions.
If they disagree with this installed skill, use the review's current instructions.
