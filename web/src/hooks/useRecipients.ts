import { createContext, useContext } from "react";
import type { RecipientOption } from "@/wire/RecipientOption";
import type { Recipient } from "@/wire/Recipient";
export const ReviewRecipients = createContext<RecipientOption[]>([]);
export function useAlternatives(action: string) {
  return useContext(ReviewRecipients).filter(
    (option) => !option.defaultFor.includes(action),
  );
}

export function useHasRecipients() {
  return useContext(ReviewRecipients).length > 0;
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
