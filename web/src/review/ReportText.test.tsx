import { fireEvent, render, screen } from "@testing-library/react";
import { expect, it, vi } from "vitest";
import { ReportText } from "./ReportText";
import { lens } from "./diff/testing";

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
