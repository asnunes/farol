import type { Recipient } from "@/wire/Recipient";
import { useState } from "react";
import type { GitHubState } from "@/hooks/useGitHub";
import type { OpenedPullView, PullDraftView } from "@/api";

/** What the Create pull request form holds: the title and description being
 * written, whether the agent was asked for a draft, and whether the pull
 * request is being opened.
 *
 * The agent's draft lands while the form is open, and replaces what is in it
 * only when the reviewer asked for one: a draft arriving on its own never
 * overwrites what they typed. */
export function usePullRequestForm(
  draft: PullDraftView | null,
  github: GitHubState,
) {
  const [title, setTitle] = useState("");
  const [body, setBody] = useState("");
  const [opened, setOpened] = useState<OpenedPullView | null>(null);

  return {
    title,
    body,
    setTitle,
    setBody,
    creating: github.creating,
    /** Start from the agent's draft when the form is still empty. */
    begin: () => {
      if (draft && !title && !body) {
        setTitle(draft.title);
        setBody(draft.body);
      }
    },
    generate: async (...to: [Recipient?]) => {
      const generated = await github.generatePullDraft(...to);

      if (!generated) return;
      setTitle(generated.title);
      setBody(generated.body);
    },
    /** The pull request, once it is open, for the dialog to say where. */
    opened,
    create: async () => {
      setOpened(await github.openPull(title, body));
    },
  };
}

export type PullRequestForm = ReturnType<typeof usePullRequestForm>;
