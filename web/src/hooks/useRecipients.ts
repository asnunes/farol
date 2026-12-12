import { createContext, useContext } from "react";
import type { RecipientOption } from "@/wire/RecipientOption";
import type { Recipient } from "@/wire/Recipient";
import type { Login } from "@/wire/Login";

export const OpenAgentSettings = createContext<(() => void) | null>(null);
export const ReviewRecipients = createContext<Destination[]>([]);

export function useDefaultRecipient(action = "thread.answer") {
  return useContext(ReviewRecipients).find((option) =>
    option.defaultFor.includes(action),
  );
}

export function useOrigin() {
  return useContext(ReviewRecipients).find(
    (option) => option.recipient.kind === "origin",
  );
}

export function useAlternatives(action: string) {
  return useContext(ReviewRecipients).filter(
    (option) => selectable(option) && !option.defaultFor.includes(action),
  );
}

export function useHasRecipients() {
  return useContext(ReviewRecipients).some(selectable);
}

export function useRecipientLabel() {
  const options = useContext(ReviewRecipients);

  return (recipient: Recipient | undefined, fallback: string | null) => {
    if (!recipient) return fallback;

    return (
      options.find((option) =>
        option.recipient.kind === "origin"
          ? recipient.kind === "origin"
          : recipient.kind === "independent" &&
            option.recipient.provider === recipient.provider,
      )?.label ?? fallback
    );
  };
}

function selectable(option: Destination) {
  return !option.checking && option.login !== "signed-out";
}

type Destination = RecipientOption & { login?: Login; checking?: boolean };
