import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, expect, it, vi } from "vitest";
import { BlockFiles } from "./BlockFiles";
import { TooltipProvider } from "@/components/ui/tooltip";
import { block, lens, noComments } from "./diff/testing";
import { scrollToLens } from "@/lib/scroll";

vi.mock("@/lib/scroll", () => ({ scrollToLens: vi.fn() }));
afterEach(() => {
  cleanup();
  vi.clearAllMocks();
});

it.each(["reference", "block"] as const)(
  "closes files and returns to the %s explanation",
  (source) => {
    const origin = document.createElement("section");

    origin.dataset.lensKey = "pr:overview";
    const link = document.createElement("button");

    origin.append(link);
    const summary = lens({ key: "block:checkout:summary" });

    const { container } = render(
      <BlockFiles
        block={block("checkout", [], { title: "Checkout", lenses: [summary] })}
        view="unified"
        onView={vi.fn()}
        files={{ isOpen: () => false, set: vi.fn() }}
        comments={noComments()}
        drifted={new Map()}
        sourceLink={{ current: source === "reference" ? link : null }}
        onCite={vi.fn()}
        onSeen={vi.fn()}
        onToggleViewed={vi.fn()}
      />,
      { wrapper: TooltipProvider },
    );

    fireEvent.click(screen.getByRole("button", { name: "Files in Checkout" }));
    const disclosure = container.querySelector("details")!;

    expect(disclosure.open).toBe(true);
    fireEvent.click(screen.getByRole("button", { name: "Back to behavior" }));
    expect(disclosure.open).toBe(false);
    expect(scrollToLens).toHaveBeenCalledWith(
      source === "reference" ? "pr:overview" : summary.key,
    );
  },
);
