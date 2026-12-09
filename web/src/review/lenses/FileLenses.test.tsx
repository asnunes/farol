import { fireEvent, render, screen } from "@testing-library/react";
import { expect, it, vi } from "vitest";
import { FileLenses } from "./FileLenses";
import { file, lens, noComments } from "@/review/diff/testing";
import type { LensView } from "@/api";

const tests: LensView = lens({
  id: "tests",
  key: "file:src/a.rs:tests",
  title: "Tests",
  text: "- a failure inside the window is tried again",
  writtenAt: "a1b2c3d",
  target: { kind: "file", path: "src/a.rs" },
});

const none = () => {};

it("hides and shows a file's lens with the eye, keeping its name", () => {
  render(
    <FileLenses
      file={file({ lenses: [tests] })}
      open={false}
      onToggleOpen={none}
      onCite={none}
      onSeen={none}
      comments={noComments()}
    />,
  );
  expect(screen.getByText(/tried again/)).toBeTruthy();

  fireEvent.click(screen.getByRole("button", { name: "Hide Tests" }));
  expect(screen.queryByText(/tried again/)).toBeNull();
  expect(screen.getByText("Tests")).toBeTruthy();

  fireEvent.click(screen.getByRole("button", { name: "Show Tests" }));
  expect(screen.getByText(/tried again/)).toBeTruthy();
});

it("shows the configured highlight reason in the optional file view", () => {
  render(
    <FileLenses
      file={file({ highlights: [reference] })}
      open={false}
      onToggleOpen={none}
      onCite={none}
      onSeen={none}
      comments={noComments()}
    />,
  );
  expect(screen.getByText(/: the whole retry rule/)).toBeTruthy();
});

it("draws nothing for a file no lens speaks about", () => {
  const { container } = render(
    <FileLenses
      file={file()}
      open={false}
      onToggleOpen={none}
      onCite={none}
      onSeen={none}
      comments={noComments()}
    />,
  );

  expect(container.innerHTML).toBe("");
});

it("offers the lens check without requiring the full file", () => {
  const toggle = vi.fn();

  render(
    <FileLenses
      file={file({ lenses: [tests] })}
      open={false}
      onToggleOpen={toggle}
      onCite={none}
      onSeen={none}
      comments={noComments()}
    />,
  );

  expect(
    screen.getByRole("checkbox", { name: "Mark Tests as seen" }),
  ).toBeTruthy();
  fireEvent.click(screen.getByRole("button", { name: "Show code" }));
  expect(toggle).toHaveBeenCalled();
});

it("folds away with the code once the file is marked read", () => {
  const { container } = render(
    <FileLenses
      file={file({ lenses: [tests], viewed: true })}
      open={false}
      onToggleOpen={none}
      onCite={none}
      onSeen={none}
      comments={noComments()}
    />,
  );

  expect(container.innerHTML).toBe("");
});

it("says why a lens opens the file", () => {
  render(
    <FileLenses
      file={file({
        lenses: [
          {
            ...tests,
            id: "smell",
            title: "Smell",
            text: "the rule is written twice",
          },
        ],
      })}
      open
      onToggleOpen={none}
      onCite={none}
      onSeen={none}
      comments={noComments()}
    />,
  );
  expect(screen.getByText("the rule is written twice")).toBeTruthy();
});

const reference = {
  id: "rule",
  target: { kind: "file" as const, path: "src/a.rs" },
  display: "link" as const,
  initialCollapsed: false,
  changed: false,
  highlight: { id: "focus", title: "Focus", reason: "the whole retry rule" },
};
