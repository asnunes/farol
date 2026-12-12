import { createContext, useContext, useState } from "react";
import { worktreeKey } from "@/lib/session";
import type { RecipientOption } from "@/wire/RecipientOption";
import type { Recipient } from "@/wire/Recipient";
import type { AgentDomain } from "@/wire/AgentDomain";

export const ReviewRecipients = createContext<RecipientOption[]>([]);
export const OpenAgentSettings = createContext<
  ((anchor: string) => void) | null
>(null);
export const SettingsVisible = createContext(false);
export const ThreadDestination = createContext<Destination | null>(null);

export function useDestination(domain: AgentDomain, thread?: string) {
  const options = useContext(ReviewRecipients).filter(
    (o) => o.domain === domain,
  );

  const [key, setKey] = useState(() => (thread ? readChoice(thread) : null));

  const selected =
    options.find((o) => recipientKey(o.recipient) === key) ?? options.at(0);

  const choose = (option: RecipientOption) => {
    setKey(recipientKey(option.recipient));
    if (thread) rememberChoice(thread, option.recipient);
  };

  return {
    domain,
    options,
    selected,
    choose,
    to: selected ? ([selected.recipient] as [Recipient]) : ([] as []),
  };
}

export function useThreadDestination() {
  const destination = useContext(ThreadDestination);

  if (!destination) throw new Error("A thread must own its Ask selection.");

  return destination;
}

export function useHasRecipients(domain: AgentDomain) {
  return useContext(ReviewRecipients).some((o) => o.domain === domain);
}

export function rememberChoice(thread: string, recipient: Recipient) {
  try {
    localStorage.setItem(storageKey(thread), recipientKey(recipient));
  } catch {
    /* The current selection still lives in the editor. */
  }
}

export type Destination = ReturnType<typeof useDestination>;

function readChoice(thread: string) {
  try {
    return localStorage.getItem(storageKey(thread));
  } catch {
    return null;
  }
}

function storageKey(thread: string) {
  return `farol:ask:${worktreeKey()}:${thread}`;
}

function recipientKey(r: Recipient) {
  return r.kind === "origin" ? "origin" : `provider:${r.provider}`;
}
