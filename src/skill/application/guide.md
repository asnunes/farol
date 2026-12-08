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

Explain the change and its decisions before its mechanics. Within each lens,
connect successive paragraphs through the behavior being described. Mention files
where they support that reasoning. Keep supporting links discreet; attach a
concrete reason when using a selected highlight. Do not turn every file into a
heading or repeat the same explanation across lenses and notes.

The block context names its problem in one sentence. The lens answers carry its
explanation. File and line notes supply local context when needed. Separate
explanations from judgments; follow lenses that ask for a judgment explicitly.

## Runtime context

The definitions below are personal configuration, not repository facts. Gather
the repository, comparison base, HEAD, changed paths, map and current instructions
from the CLI. A review imported from another author uses that author's snapshot
of definitions; `lens pending` and `lens show` expose the applicable instructions.
If they disagree with this installed skill, use the review's current instructions.
