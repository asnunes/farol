import { Kbd } from "@/components/ui/kbd";
import type { ReactNode } from "react";

export function ShortcutKey({ children }: ShortcutKeyProps) {
  return (
    // `min-w` with padding rather than a fixed square: every other key on the
    // bar is one character, and `Ctrl+B` is six.
    <Kbd className="h-[1.35rem] min-w-[1.35rem] justify-center rounded border border-rule-strong bg-sunken px-1 text-[0.6875rem] text-ink-soft">
      {children}
    </Kbd>
  );
}

type ShortcutKeyProps = { children: ReactNode };
