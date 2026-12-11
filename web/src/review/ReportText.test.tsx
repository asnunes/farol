import { act, fireEvent, render, screen } from "@/testing/queries";
import { expect, it, vi } from "vitest";
import { ReportText } from "./ReportText";
import { block, lens, noComments, review } from "./diff/testing";
import { PassageContext } from "./Passage";

it("connects a declared mention to its code and leaves code examples literal", () => {
  const cite = vi.fn();

  const answer = lens({
    text: "Retry the [operation](ref:retry). The example `AGENTS.md:3` stays literal.",
    references: [
      {
        id: "retry",
        target: {
          kind: "lines",
          path: "src/retry.rs",
          side: "old",
          from: 90,
          to: 91,
        },
        display: "link",
        highlight: null,
        initialCollapsed: true,
        changed: false,
      },
    ],
  });

  render(<ReportText lens={answer} onCite={cite} />);
  fireEvent.click(screen.getByRole("button", { name: "operation" }));
  expect(cite).toHaveBeenCalledWith({
    kind: "lines",
    text: "retry",
    path: "src/retry.rs",
    side: "old",
    from: 90,
    to: 91,
  });
  expect(screen.getByText("AGENTS.md:3").tagName).toBe("CODE");
});

it("keeps external links separate from declared review references", () => {
  render(
    <ReportText
      lens={lens({
        text: "See [documentation](https://example.test/docs) and `[example](ref:code)`.",
      })}
      onCite={vi.fn()}
    />,
  );
  expect(
    screen.getByRole("link", { name: "documentation" }).getAttribute("href"),
  ).toBe("https://example.test/docs");
  expect(screen.queryByRole("button")).toBeNull();
});

it("keeps a focused reference mounted while using the latest navigation callback", () => {
  const first = vi.fn();
  const latest = vi.fn();

  const answer = lens({
    text: "Read [implementation](ref:implementation).",
    references: [
      {
        id: "implementation",
        target: { kind: "file", path: "a.rs" },
        display: "link",
        highlight: null,
        initialCollapsed: true,
        changed: false,
      },
    ],
  });

  const { rerender } = render(<ReportText lens={answer} onCite={first} />);
  const link = screen.getByRole("button", { name: "implementation" });

  act(() => link.focus());
  rerender(<ReportText lens={{ ...answer, seen: true }} onCite={latest} />);

  expect(screen.getByRole("button", { name: "implementation" })).toBe(link);
  expect(document.activeElement).toBe(link);
  fireEvent.click(link);
  expect(first).not.toHaveBeenCalled();
  expect(latest).toHaveBeenCalledWith(
    expect.objectContaining({ path: "a.rs" }),
  );
});

it.each(["paragraph", "list"] as const)(
  "keeps a %s reference focused when its disclosure opens",
  (kind) => {
    const answer = lens({
      text:
        (kind === "list" ? "- " : "") +
        "Read [implementation](ref:implementation).",
      references: [
        {
          id: "implementation",
          target: { kind: "file", path: "a.rs" },
          display: "link",
          highlight: {
            id: "focus",
            title: "Focus",
            reason: "Inspect this condition.",
          },
          initialCollapsed: true,
          changed: false,
        },
      ],
    });

    const { container } = render(
      <PassageContext.Provider
        value={{
          review: review([block("core", ["a.rs"])]),
          view: "unified",
          onView: vi.fn(),
          comments: noComments(),
          openFile: vi.fn(),
        }}
      >
        <ReportText lens={answer} onCite={vi.fn()} />
      </PassageContext.Provider>,
    );

    const link = screen.getByRole("button", { name: "implementation" });

    const passage = container.querySelector(
      '[data-reference="implementation"]',
    );

    act(() => link.focus());
    fireEvent.click(link);

    expect(screen.getByRole("button", { name: "implementation" })).toBe(link);
    expect(document.activeElement).toBe(link);
    expect(link.getAttribute("aria-expanded")).toBe("true");
    expect(container.querySelector('[data-reference="implementation"]')).toBe(
      passage,
    );
    expect(
      container.querySelectorAll('[data-reference="implementation"]'),
    ).toHaveLength(1);
    expect(passage?.textContent).toContain("Inspect this condition.");
  },
);
