# Farol skills

Install the executable first using the [installation guide](install.md).
The binary generates the Farol skill from your personal authoring configuration.
PR context and publication also use Git, an authenticated GitHub CLI (`gh`), and Bash.

## Install the complete set

Choose the skills root used by your agent, for example:

```bash
farol skill install --dir ~/.agents/skills
```

This installs the generated `farol/SKILL.md`, the companion skills and the executable
checkout helper together. It replaces only Farol's named artifacts. A symlink at
one of those destinations is replaced without editing its target.

Configure lenses, global highlights and lens-specific additions in **Settings →
Review authoring**. The `SKILL.md` document at the bottom previews unsaved changes.
Saving updates registered installations. To inspect or refresh them from the CLI:

```bash
farol skill render
farol skill refresh
```

A failed refresh reports the saved configuration and the destination to fix. It
does not undo the configuration. Run the suggested install command after correcting
the destination. A running agent may have already loaded older instructions;
`farol lens pending` and `farol lens show` provide the current instruction version.

## Choose a workflow

| Skill | Use it for | Skill prerequisites |
|---|---|---|
| `farol` | Shared map principles, context, reading order, configured highlights, lenses, and server handling | None |
| `farol-maintain-map` | Creating or updating a map in the implementation session | `farol` |
| `farol-pr-context` | Factual PR context inside a Farol workflow | Included checkout script; Git, gh, Bash |
| `farol-map-from-review` | Preparing a map when the reviewer received a PR without one | `farol`, `farol-pr-context`; delegates to import when a map exists |
| `farol-share-map` | Exporting the author's JSON for manual delivery | `farol`; maintenance if the map needs work |
| `farol-import-map` | Obtaining a JSON from a supplied path/URL or the PR and opening it | `farol`, `farol-pr-context` |
| `farol-publish-review` | Publishing the reviewer's existing comments, reading marks, summary, and verdict | `farol` |

Ask your agent to use a skill by name. In agents that support explicit skill
mentions, select it through their skill picker or invocation syntax.

Examples:

- “Use farol-maintain-map to explain the change we just implemented.”
- “Use farol-map-from-review for this PR, which has no map.”
- “Use farol-share-map and give me the full path of the exported JSON.”
- “Use farol-import-map with this PR and the JSON I received.”
- “Use farol-publish-review to prepare the comments I already wrote for approval.”

Map explanations give the reviewer context; they do not judge the code.
Publishing preserves the reviewer's comments and severity, and requires
approval of the content and destination. The author is told that it is their own PR and chooses between publishing
comments with read marks or synchronizing only read marks. Publishing on their
own PR uses the comment verdict. The skill checks authentication with `gh`;
the app has no publication or token-configuration UI.

Export and import are separate workflows on the author's and reviewer's
machines. Export gives the author the full absolute path of the JSON as plain
text. The author attaches or sends that file manually. Import uses the supplied
path or URL first; otherwise it looks for the map in the indicated PR and asks
for the file if it cannot obtain it.

## Shared instructions

Install the complete set in one scope so sibling references remain available.
Each workflow explicitly loads its prerequisite SKILL.md files; dependencies
are not assumed to load automatically. The PR checkout script travels with
`farol-pr-context` and does not depend on a maintainer's home directory.

The set adapts the existing local Farol and PR-context skills. It does not
rename or modify a separately installed personal `pr-context` skill.

This version installs no AI hooks or language-configuration mechanism. Those
remain separate decisions. Skills do not fix the output language to Portuguese;
provide the desired output language in the task when needed.

Choose a skills root supported by your agent. Successful
file installation does not establish equivalent model behavior in every agent.
