## CLI workflow

Check `farol --version` and relevant `--help` before authoring. If unavailable,
direct the user to https://github.com/asnunes/farol/blob/main/docs/install.md.
Do not assume their repository contains Farol's build commands.

1. Inspect `farol reviews`, `farol scope --base <base>` and
   `farol map derive --base <base>`. Read `farol map show --base <base>`.
2. Organize blocks with `farol block add <slug> --title '<title>' --context
   '<one sentence>'`. Use `farol block --help` and `farol file --help` to assign
   every changed file to one block and establish reading order. Keep unrelated
   leftovers explicit instead of inventing a thematic relationship.
3. Run `farol lens pending --base <base>` for applicable lenses, prompts, targets
   and required instruction versions. Inspect an answer with
   `farol lens show <lens> --block <block> --base <base>`.
4. Draft the explanations and complete the editor and reviewer loop before
   submitting them. Submit the accepted text as JSON with
   `farol lens write <lens> --block <block> --input <answer.json>
   --base <base>`. Use `--file <path>` for file lenses and neither target flag for
   PR lenses. Obtain actual IDs and versions from the CLI, not from this example.
5. After code changes, inspect pending answers. Rewrite changed explanations.
   For an explanation that still holds, use `farol lens keep <lens> --block
   <block> --instructions-version <version> --base <base>`. If a reference's
   original coordinates contain different code, revise it deliberately.
6. Confirm that the report contains the version accepted by the reviewer. Run
   `farol map check --base <base>` and `farol lens pending --base <base>`.
   For every written answer, run `farol lens show` and read each reference's
   lines at HEAD next to the phrase that links them; fix any reference whose
   excerpt does not show what its phrase claims before opening the review.
   Finish with `farol open <base>` and give the review URL. Respect the existing
   browser preference unless the user explicitly requested an override.

### Answer input

The following shape is illustrative. Replace placeholders using the current
review and configuration. Declare only references used by actual Markdown links.

```json
{
  "instructionsVersion": "<version from pending/show>",
  "text": "The [condition](ref:condition) determines whether the operation succeeds.",
  "references": [{
    "id": "condition",
    "target": {"kind": "lines", "path": "<review path>", "side": "new", "from": 1, "to": 3},
    "display": "excerpt"
  }],
  "highlights": [],
  "representedPaths": ["<review path>"]
}
```

A file target is `{"kind":"file","path":"<review path>"}` and uses `link`.
A highlight occurrence contains `referenceId`, `highlightId` and a nonempty
`reason`. Use at most one highlight per reference ID; distinct mentions may
reference the same code. The highlight must be selected by that lens.
Declare the files actually explained in `representedPaths`; highlighted paths
are included automatically. Supporting links need not grant reading credit.
An empty answer has empty references, occurrences and represented paths.

The CLI rejects invalid targets, unknown selections, unmatched anchors, invalid
ranges, stale instruction versions and presentation overrides. Follow its field,
reason and correction, then resubmit. It preserves the previous answer on failure.
Do not silently fall back to unlinked text when a declared reference is invalid.

For a thread requesting CLI delivery, use `farol thread ack <id>` and
`farol thread reply <id> --text '<reply>'`. When the request asks for a chat
answer, answer in chat. Do not close a thread unless asked. Publish pending
GitHub comments or synchronize read marks only through the explicit review
workflow and its authorization. Use the companion skills for import, sharing,
PR context and review publication.
