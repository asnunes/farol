import { fireEvent, render, screen, within } from "@testing-library/react";
import { beforeAll, describe, expect, it, vi } from "vitest";
import { TooltipProvider } from "@/components/ui/tooltip";
import { Sidebar } from "./Sidebar";
import { block, file as fileView, lens, review } from "@/review/diff/testing";
import type { CommentView, FileView, ReviewView } from "@/api";

describe("telling the files in the sidebar apart", () => {
  // Radix measures what it is about to place, and jsdom has no observer to
  // measure with. Nothing here asserts on size, so a stub that never fires is
  // enough to let a tooltip open.
  beforeAll(() => {
    vi.stubGlobal(
      "ResizeObserver",
      class {
        observe() {}
        unobserve() {}
        disconnect() {}
      },
    );
  });

  it("lists the pull request's lenses first and a block's before its files, marking what was seen", () => {
    const architecture = lens({
      id: "Architecture",
      key: "block:first:Architecture",
      target: { kind: "block", slug: "first" },
    });

    const r = review([block("first", ["a.rs"], { lenses: [architecture] })]);

    r.lenses = [lens({ id: "Overview", seen: true })];
    show(r);

    const items = [...document.querySelectorAll(".lensitem, .fileitem")].map(
      (el) => el.textContent,
    );

    expect(items[0]).toContain("Overview");
    expect(items[1]).toContain("Architecture");
    expect(items[2]).toContain("a.rs");
    expect(
      document.querySelector(".lensitem[data-seen=true]")?.textContent,
    ).toContain("Overview");
  });

  it("shows a unique name alone, with the path only in the tooltip", async () => {
    show(review([block("first", ["web/src/App.tsx"])]));

    const row = screen.getByRole("button", { name: "web/src/App.tsx" });

    expect(row.textContent).toContain("App.tsx");
    expect(row.textContent).not.toContain("web/src");

    fireEvent.focus(row);
    expect((await tooltip()).textContent).toContain("web/src/App.tsx");
  });

  it("separates homonyms that sit in different blocks", () => {
    // The map decides which block a file reads under, so two `mod.rs` are only
    // ever seen side by side in the sidebar — a per-block comparison would call
    // both of them unique.
    show(
      review([
        block("first", ["web/src/App.tsx", "src/map/mod.rs"]),
        block("second", ["src/diff/mod.rs"]),
      ]),
    );

    expect(named("src/map/mod.rs").textContent).toBe("map/mod.rs");
    expect(named("src/diff/mod.rs").textContent).toBe("diff/mod.rs");
    expect(named("web/src/App.tsx").textContent).not.toContain("web");
  });

  it("keeps adding segments until the directories differ", () => {
    show(
      review([
        block("first", ["src/map/domain/mod.rs"]),
        block("second", ["src/diff/domain/mod.rs"]),
      ]),
    );

    expect(named("src/map/domain/mod.rs").textContent).toBe(
      "map/domain/mod.rs",
    );
    expect(named("src/diff/domain/mod.rs").textContent).toBe(
      "diff/domain/mod.rs",
    );
  });

  it("keeps a file note, next to its path", async () => {
    show(
      review([
        {
          ...block("one", []),
          files: [file("src/gen/schema.rs", { note: "generated" })],
        },
      ]),
    );

    fireEvent.focus(named("src/gen/schema.rs"));

    const text = (await tooltip()).textContent ?? "";

    expect(text).toContain("src/gen/schema.rs");
    expect(text).toContain("generated");
  });

  it("names the row by its whole path and opens the tooltip on keyboard focus", async () => {
    // A screen reader hears the path even where the eye sees only the name,
    // and reaching the row by Tab is enough to be told the rest.
    show(review([block("first", ["src/map/domain/mod.rs"])]));

    const row = screen.getByRole("button", { name: "src/map/domain/mod.rs" });

    expect(screen.queryByRole("tooltip")).toBeNull();

    row.focus();
    fireEvent.focus(row);

    expect(
      within(await tooltip()).getByText("src/map/domain/mod.rs"),
    ).toBeTruthy();
  });

  it("counts the reader's own comments on the row of the file they are on", () => {
    // The count is the only place an open question shows before the file is
    // opened, so it has to be the real number and it has to be per file.
    show(
      review([block("first", ["src/map/mod.rs", "src/diff/mod.rs"])]),
      vi.fn(),
      [
        comment("src/map/mod.rs", "a"),
        comment("src/map/mod.rs", "b"),
        comment("src/other.rs", "c"),
      ],
    );

    expect(named("src/map/mod.rs").querySelector(".asked")?.textContent).toBe(
      "2",
    );
    expect(named("src/diff/mod.rs").querySelector(".asked")).toBeNull();
  });

  it("says what the change did to each file, before its name", () => {
    // A deleted file looked like any other until it was opened.
    show(
      review([
        {
          ...block("one", []),
          files: [file("gone.rs", { status: "deleted" }), file("kept.rs")],
        },
      ]),
    );

    expect(
      named("gone.rs").querySelector(".status")?.getAttribute("aria-label"),
    ).toBe("Deleted");
    expect(
      named("kept.rs").querySelector(".status")?.getAttribute("aria-label"),
    ).toBe("Modified");
  });

  it("still picks the file it was clicked on", () => {
    const onPick = vi.fn();

    show(review([block("first", ["src/map/mod.rs"])]), onPick);

    fireEvent.click(named("src/map/mod.rs"));

    expect(onPick).toHaveBeenCalledWith("src/map/mod.rs");
  });

  it("marks a block done from what it holds, not from what it renders", () => {
    // Its file is rendered under an earlier block, so this one renders nothing.
    // Counted off the rendered list it could never be finished at all — the
    // reader would be left with a block they have no way to tick off.
    const { container } = show(
      review([
        block("first", ["src/shared.rs"]),
        block("second", [], { totalFiles: 1, viewedFiles: 1 }),
      ]),
    );

    const blocks = container.querySelectorAll(".blk");

    expect(blocks[1].getAttribute("data-state")).toBe("done");
  });

  it("leaves a block unfinished while a file it holds elsewhere is unread", () => {
    const { container } = show(
      review([
        block("first", ["src/shared.rs"]),
        block("second", ["src/own.rs"], { totalFiles: 2, viewedFiles: 1 }),
      ]),
    );

    const blocks = container.querySelectorAll(".blk");

    expect(blocks[1].getAttribute("data-state")).toBe("todo");
  });
});

function show(
  view: ReviewView,
  onPick = vi.fn(),
  comments: CommentView[] = [],
) {
  const on = (path: string) =>
    comments.filter((c) => c.about.kind === "lines" && c.about.path === path);

  return render(
    <TooltipProvider>
      <Sidebar
        review={view}
        comments={on}
        current={null}
        onPick={onPick}
        onCheckFile={vi.fn()}
        onCheckLens={vi.fn()}
      />
    </TooltipProvider>,
  );
}

function comment(path: string, id: string): CommentView {
  return {
    id,
    revision: id,
    about: { kind: "lines", path, side: "new", from: 1, to: 1 },
    at: `${path}:1`,
    body: "why?",
    pending: null,
    replies: [],
    waiting: null,
  };
}

/** The row for a path, found the way a screen reader would name it. */
function named(path: string): HTMLElement {
  return screen.getByRole("button", { name: path });
}

/** Radix renders the content twice while open — once on screen, once for
 * assistive tech — so the visible one is taken by role. */
function tooltip(): Promise<HTMLElement> {
  return screen.findByRole("tooltip");
}

/** A file under review, at a path. */
function file(path: string, over: Partial<FileView> = {}): FileView {
  return fileView({ path, ...over });
}
