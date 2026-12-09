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
not compressed wording. Treat length guidance as a signal to edit, never a
target to fill or a rigid limit.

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

Before submitting, reread the complete report once for repeated information and
paragraphs that can be removed without losing a reviewer decision. Keep necessary
context self-contained. Hiding excess prose in folds does not make it concise.

Keep references within the connected explanation and place relevant excerpts
where they support it. A Highlight supplies a concrete reason to inspect code;
a supporting link stays discreet. The block context names its problem in one
sentence. Local details belong in file or line notes when they are needed there.

## Runtime context

The definitions below are personal configuration, not repository facts. Gather
the repository, comparison base, HEAD, changed paths, map and current instructions
from the CLI. A review imported from another author uses that author's snapshot
of definitions; `lens pending` and `lens show` expose the applicable instructions.
If they disagree with this installed skill, use the review's current instructions.
