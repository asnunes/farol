import { receiveNudge } from "./lib/watch";
import { bindSession } from "./lib/session";
import {
  act,
  fireEvent,
  render,
  screen,
  waitFor,
  within,
} from "@/testing/queries";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import App from "./App";
import { ReviewDirectory } from "./review/ReviewDirectory";
import {
  block,
  comment,
  file as fileView,
  lens,
  pull,
  review as reviewOf,
} from "./review/diff/testing";
import { api, type FileDiff, type FileView, type ReviewView } from "./api";

bindSession({
  id: "fixture",
  repo: "repo",
  key: "tree",
  alias: "test",
  root: "/repo",
  branch: "main",
  base: "main",
  available: true,
});

/** A file under review, at a path. */
function file(path: string, over: Partial<FileView> = {}): FileView {
  return fileView({ path, additions: 2, ...over });
}

/** Two blocks of three files, nothing read: what most of these tests start from. */
function review(over: Partial<ReviewView> = {}): ReviewView {
  return reviewOf(
    [
      block("first", [file("src/a.rs"), file("src/b.rs")], {
        title: "The change itself",
        context: "why it exists",
      }),
      block("second", [file("src/c.rs")], { title: "The wiring" }),
    ],
    { firstUnread: null, ...over },
  );
}

/** Tick a file off, and bring the counts with it — the server recomputes them
 * from the marks, so a stub that moved one without the others would hand the
 * page a review no server would ever send. */
function markViewed(review: ReviewView, path: string, viewed: boolean) {
  for (const file of review.blocks.flatMap((b) => b.files)) {
    if (file.path === path) {
      file.directlyViewed = viewed;
      file.viewed = viewed || file.covered;
    }
  }
  for (const block of review.blocks) {
    block.viewedFiles = block.files.filter((f) => f.viewed).length;
  }
  review.viewedFiles = review.blocks
    .flatMap((b) => b.files)
    .filter((f) => f.viewed).length;
}

/** The first file in reading order nobody has read: blocks in order, which is
 * the walk the server makes. */
function firstUnread(review: ReviewView): string | null {
  const order = review.blocks.flatMap((b) => b.files);

  return order.find((f) => !f.viewed)?.path ?? null;
}

/** Keep supporting requests out of assertions about review and diff loading. */
function aside(url: string): Response | null {
  if (url === "/api/config") {
    return new Response(JSON.stringify({ settings: [] }));
  }
  if (url.startsWith("/api/sessions/fixture/comments")) {
    return new Response(
      '{"files":{},"lenses":{},"blocks":{},"drifted":[],"unreadable":[]}',
      {
        headers: { "content-type": "application/json" },
      },
    );
  }
  if (url === "/api/sessions/fixture/github") {
    return new Response(JSON.stringify(pull()), {
      headers: { "content-type": "application/json" },
    });
  }

  return null;
}

const emptyDiff: FileDiff = {
  path: "",
  status: "modified",
  hunks: [],
  binary: false,
  additions: 0,
  deletions: 0,
  lineCount: 0,
};

/** The file the page says the reader is on. Every file is on the page now, so
 * the first header in the document is not an answer to that question. */
function reading(): string {
  return document.querySelector(".pane")?.getAttribute("data-current") ?? "";
}

async function waitForReading(name: string) {
  await waitFor(() => expect(reading()).toContain(name));
}

/** Record whether navigation reaches a file, a block heading or a lens. */
const scrolls: string[] = [];

async function waitForScrollTo(name: string) {
  await waitFor(() => expect(scrolls.at(-1) ?? "").toContain(name));
}

/** One file's section, for the assertions that would otherwise match the same
 * thing once per file on the page. */
function section(path: string): HTMLElement {
  const found = document.querySelector<HTMLElement>(`[data-path="${path}"]`);

  if (!found) throw new Error(`no section for ${path}`);

  return found;
}

/** The block band above the diff. The sidebar carries the same titles, so a
 * bare text query would not say which one is being read. */
function currentBlock(): string {
  return document.querySelector(".report-block h2")?.textContent ?? "";
}

/** Stand in for the backend: the component only ever talks to it over fetch. */
function serve(state: { review: ReviewView }) {
  const viewedCalls: Array<{
    path: string;
    viewed: boolean;
    contentVersion: string;
  }> = [];

  vi.stubGlobal(
    "fetch",
    vi.fn(async (input: RequestInfo | URL, init?: RequestInit) => {
      const url = String(input);
      const noComments = aside(url);

      if (noComments) return noComments;
      if (url.startsWith("/api/sessions/fixture/review")) {
        // Derived when the answer goes out, not when the fixture was built:
        // tests tick files off by hand afterwards, and the server would be
        // answering for the review as it stands at the request.
        return new Response(
          JSON.stringify({
            ...state.review,
            firstUnread: firstUnread(state.review),
          }),
          { headers: { "content-type": "application/json" } },
        );
      }
      if (url.startsWith("/api/sessions/fixture/file")) {
        const path = new URL(url, "http://x").searchParams.get("path") ?? "";

        return new Response(JSON.stringify({ ...emptyDiff, path }), {
          headers: { "content-type": "application/json" },
        });
      }
      if (url.startsWith("/api/sessions/fixture/viewed")) {
        const body = JSON.parse(String(init?.body));

        viewedCalls.push(body);
        // Kept, the way the server keeps it: the next `/api/sessions/fixture/review` is what the
        // page folds and counts from, so a stub that took the mark and forgot
        // it would leave the page answering to nothing.
        markViewed(state.review, body.path, body.viewed);

        return Response.json({
          ...state.review,
          firstUnread: firstUnread(state.review),
        });
      }
      throw new Error(`unexpected request to ${url}`);
    }),
  );

  return viewedCalls;
}

/** A screen of a given width, as the page is able to ask about it.
 *
 * jsdom has no layout, so `matchMedia` is the whole of what the component can
 * see — which is also why the page decides this with a query rather than by
 * measuring. The returned function drags the window, the way a real one fires
 * the listener the page subscribed with. */
function screenIs(px: number) {
  const listeners = new Set<() => void>();
  let width = px;

  vi.stubGlobal("matchMedia", (query: string) => ({
    // The one query the page asks: Tailwind's `md`, read backwards.
    matches: query.includes("48rem") ? width < 768 : false,
    addEventListener: (_: string, fn: () => void) => listeners.add(fn),
    removeEventListener: (_: string, fn: () => void) => listeners.delete(fn),
  }));

  return (next: number) => {
    width = next;
    act(() => listeners.forEach((fn) => fn()));
  };
}

beforeEach(() => {
  history.replaceState(null, "", "/");
  // jsdom has neither of these, and the page is built on both: it scrolls to
  // move and watches sections to know where the reader is.
  scrolls.length = 0;
  Element.prototype.scrollIntoView = function (this: HTMLElement) {
    scrolls.push(
      this.dataset.path ?? this.dataset.block ?? this.dataset.lensKey ?? "",
    );
  };

  // Radix measures what it is about to place, and jsdom has no observer to
  // measure with. Nothing here asserts on size, so a stub that never fires is
  // enough to let a tooltip open.
  vi.stubGlobal(
    "ResizeObserver",
    class {
      observe() {}
      unobserve() {}
      disconnect() {}
    },
  );

  // The page subscribes on mount; without a stub jsdom throws.
  vi.stubGlobal(
    "EventSource",
    class {
      addEventListener() {}
      removeEventListener() {}
      close() {}
    },
  );
});

afterEach(() => {
  vi.unstubAllGlobals();
  vi.restoreAllMocks();
});

it("offers nothing to send to a pull request in a self review", async () => {
  vi.stubGlobal(
    "fetch",
    vi.fn(async (input: string) => {
      const url = String(input);

      return (
        aside(url) ??
        new Response(
          JSON.stringify(
            url === "/api/sessions/fixture/review" ? review() : emptyDiff,
          ),
        )
      );
    }),
  );
  render(<App />);
  await screen.findByRole("progressbar", { name: /of 3 files seen/ });
  expect(screen.queryByRole("button", { name: /Submit review/ })).toBeNull();
  expect(
    vi
      .mocked(fetch)
      .mock.calls.some(([url]) => /\/api\/(publish|token)/.test(String(url))),
  ).toBe(false);
});

describe("landing", () => {
  it("lays the whole review out in reading order, blocks and all", async () => {
    // One page rather than one file at a time, in the order the session chose.
    serve({ review: review() });
    render(<App />);
    await waitForReading("a.rs");

    const shown = [...document.querySelectorAll("[data-path]")].map(
      (el) => (el as HTMLElement).dataset.path,
    );

    expect(shown).toEqual(["src/a.rs", "src/b.rs", "src/c.rs"]);
    expect(
      [...document.querySelectorAll(".report-block h2")].map(
        (h) => h.textContent,
      ),
    ).toEqual(["The change itself", "The wiring"]);
  });

  it("renders the session's prose as the markdown it was written in", async () => {
    // Block context and file notes are written by hand, and they name code:
    // backticks are how that is spelled. Showing them raw makes the page look
    // like it lost a step.
    const r = review();

    r.blocks[0].context = "The `Hunk` already carried `newStart`.";
    r.blocks[0].files[0].note = "Reuse `FileDiff` here.";
    serve({ review: r });
    render(<App />);
    await waitForReading("a.rs");

    const band = document.querySelector(".report-block");

    expect(band?.querySelector("code")?.textContent).toBe("Hunk");
    expect(band?.textContent).not.toContain("`");

    const note = document.querySelector(".filenote");

    expect(note?.querySelector("code")?.textContent).toBe("FileDiff");
  });

  it("resumes at the first file that has not been read", async () => {
    // Every file is on the page, so resuming means being taken there rather
    // than being shown it alone.
    const r = review();

    r.blocks[0].files[0].viewed = true;
    r.viewedFiles = 1;
    serve({ review: r });

    render(<App />);
    await waitForScrollTo("b.rs");
  });

  it("shows the success marker once everything is read", async () => {
    const r = review();

    r.blocks.forEach((b) => b.files.forEach((f) => (f.viewed = true)));
    r.viewedFiles = 3;
    serve({ review: r });

    render(<App />);
    await waitFor(() =>
      expect(screen.getByTitle("Everything read")).toBeTruthy(),
    );
  });
});

describe("keyboard navigation", () => {
  it("moves from the last PR lens to the block heading, then to its next lens", async () => {
    const overview = lens({ id: "overview", title: "Overview" });

    const summary = lens({
      id: "summary",
      title: "Summary",
      key: "block:core:summary",
      target: { kind: "block", slug: "core" },
    });

    const architecture = lens({
      id: "architecture",
      title: "Architecture",
      key: "block:core:architecture",
      target: { kind: "block", slug: "core" },
    });

    const state = reviewOf(
      [
        block("core", ["src/a.rs"], {
          title: "The behavior",
          context: "Why it changes.",
          lenses: [summary, architecture],
        }),
      ],
      { lenses: [overview], firstUnread: "lens:pr:overview" },
    );

    serve({ review: state });
    vi.spyOn(api, "review").mockResolvedValue(state);
    render(<App />);
    await waitForReading("lens:pr:overview");
    await waitForScrollTo("pr:overview");

    fireEvent.keyDown(window, { key: "j" });
    await waitForScrollTo("core");
    expect(reading()).toBe("lens:block:core:summary");

    fireEvent.keyDown(window, { key: "j" });
    await waitForScrollTo("block:core:architecture");
    expect(reading()).toBe("lens:block:core:architecture");
  });

  it.each(["sidebar", "reference"])(
    "opens the full file from the %s without returning to the explanation",
    async (source) => {
      const summary = lens({
        id: "summary",
        title: "Summary",
        key: "block:core:summary",
        target: { kind: "block", slug: "core" },
        text: "The behavior lives in [implementation](ref:implementation).",
        references: [
          {
            id: "implementation",
            target: { kind: "file", path: "src/a.rs" },
            display: "link",
            highlight: null,
            initialCollapsed: true,
            changed: false,
          },
        ],
      });

      const state = reviewOf(
        [
          block("core", [file("src/a.rs", { folded: true })], {
            title: "The behavior",
            lenses: [summary],
          }),
        ],
        { firstUnread: "lens:block:core:summary" },
      );

      serve({ review: state });
      vi.spyOn(api, "review").mockResolvedValue(state);
      render(<App />);
      await waitForReading("lens:block:core:summary");
      await waitForScrollTo("core");
      const report = document.querySelector<HTMLElement>(".report-block")!;
      const explanation = report.querySelector<HTMLElement>(".report-lens")!;
      const fullFile = section("src/a.rs");
      const fileScroll = vi.spyOn(fullFile, "scrollIntoView");
      const reportScroll = vi.spyOn(report, "scrollIntoView");
      const lensScroll = vi.spyOn(explanation, "scrollIntoView");

      expect(fullFile.closest("details")!.open).toBe(false);

      if (source === "sidebar") {
        const sidebar = within(
          document.querySelector<HTMLElement>(".sidebar")!,
        );

        fireEvent.click(
          sidebar.getByRole("button", { name: "Files in The behavior" }),
        );
        fireEvent.click(sidebar.getByRole("button", { name: "src/a.rs" }));
      } else {
        fireEvent.click(
          within(explanation).getByRole("button", { name: "implementation" }),
        );
      }

      await waitFor(() =>
        expect(fileScroll).toHaveBeenCalledWith({ block: "start" }),
      );
      await waitFor(() => expect(fullFile.querySelector(".diff")).toBeTruthy());
      expect(fullFile.closest("details")!.open).toBe(true);
      expect(reportScroll).not.toHaveBeenCalled();
      expect(lensScroll).not.toHaveBeenCalled();
    },
  );

  it("j and k walk the reading order across block boundaries", async () => {
    serve({ review: review() });
    render(<App />);
    await waitForReading("a.rs");

    fireEvent.keyDown(window, { key: "j" });
    await waitForScrollTo("b.rs");

    // A file destination stays on that file even when it is first in its block.
    fireEvent.keyDown(window, { key: "j" });
    await waitForScrollTo("c.rs");
    expect(reading()).toContain("c.rs");

    fireEvent.keyDown(window, { key: "k" });
    await waitForScrollTo("b.rs");
  });

  it("the arrows walk the files the way j and k do", async () => {
    // Both sets exist because the reader who knows the keys and the reader who
    // is guessing are the same person on different days.
    serve({ review: review() });
    render(<App />);
    await waitForReading("a.rs");

    fireEvent.keyDown(window, { key: "ArrowDown" });
    await waitForScrollTo("b.rs");

    fireEvent.keyDown(window, { key: "ArrowUp" });
    await waitForScrollTo("a.rs");
    expect(reading()).toContain("a.rs");
  });

  it("n skips to the next file that has not been read", async () => {
    const r = review();

    r.blocks[0].files[1].viewed = true; // b.rs already read
    serve({ review: r });

    render(<App />);
    await waitForReading("a.rs");

    fireEvent.keyDown(window, { key: "n" });
    await waitForScrollTo("c.rs");
    expect(reading()).toContain("c.rs");
  });

  it("n wraps to where the server says the reading resumes", async () => {
    // The last unread file can be behind you after marking things read, and
    // the file to come back to is the same one the landing uses. Answered on
    // the server, so the key and the landing cannot end up with two ideas of
    // which file that is.
    const r = review();

    r.blocks[0].files[1].viewed = true; // b.rs
    r.blocks[1].files[0].viewed = true; // c.rs, the last file
    serve({ review: r });

    render(<App />);
    await waitForReading("a.rs");
    fireEvent.keyDown(window, { key: "ArrowDown" });
    await waitForScrollTo("b.rs");

    fireEvent.keyDown(window, { key: "n" });

    // The next unread destination is the file, not its report heading.
    await waitForScrollTo("a.rs");
  });

  it("pressing the progress count walks to the next unread file, like n", async () => {
    const r = review();

    r.blocks[0].files[1].viewed = true; // b.rs already read
    serve({ review: r });

    render(<App />);
    await waitForReading("a.rs");

    fireEvent.click(document.querySelector(".next-unread")!);
    await waitForScrollTo("c.rs");
    expect(reading()).toContain("c.rs");
  });

  it("opens Settings at its own address over the review, and closes back to it", async () => {
    // The review stays mounted underneath, so closing Settings puts the
    // reader back where they were instead of reloading the page.
    serve({ review: review() });
    render(<App />);
    await waitForReading("src/a.rs");
    const pane = document.querySelector(".pane");

    fireEvent.click(screen.getByRole("button", { name: "Settings" }));
    expect(location.pathname).toBe("/settings/general");
    expect(screen.getByRole("dialog", { name: "Settings" })).toBeTruthy();
    expect(
      document.querySelector(".pane"),
      "the review is still there underneath",
    ).toBe(pane);

    fireEvent.click(screen.getByRole("button", { name: "Review authoring" }));
    expect(location.pathname).toBe("/settings/authoring");

    fireEvent.click(screen.getByRole("button", { name: "Close settings" }));
    await waitFor(() =>
      expect(screen.queryByRole("dialog", { name: "Settings" })).toBeNull(),
    );
    // Back is how it leaves, and Back lands when the browser gets to it.
    await waitFor(() => expect(location.pathname).toBe("/"));
  });

  it("keeps the count beside the celebration once everything is read", async () => {
    // The count gave way to the celebration, and the reader lost how many
    // files the review had.
    const r = review();

    r.blocks.forEach((b) => b.files.forEach((f) => (f.viewed = true)));
    markViewed(r, "src/a.rs", true);
    serve({ review: r });

    render(<App />);

    await waitFor(() =>
      expect(document.querySelector(".progress")?.textContent).toContain("3/3"),
    );
  });

  it("n does nothing once there is nothing left unread", async () => {
    const r = review();

    r.blocks.forEach((b) => b.files.forEach((f) => (f.viewed = true)));
    serve({ review: r });

    render(<App />);
    await waitForReading("a.rs");
    scrolls.length = 0;

    fireEvent.keyDown(window, { key: "n" });

    expect(scrolls).toEqual([]);
  });

  it("lands on the first file itself when the destination is a file", async () => {
    // File navigation reaches the optional file view; lens navigation owns
    // entry through the report heading.
    serve({ review: review() });
    render(<App />);
    await waitForReading("a.rs");

    fireEvent.keyDown(window, { key: "j" }); // b.rs — inside a block, not first
    await waitForScrollTo("b.rs");

    fireEvent.keyDown(window, { key: "j" }); // c.rs — opens the second block
    await waitForScrollTo("c.rs");
    expect(reading()).toContain("c.rs");
  });

  it("brackets move a whole block at a time", async () => {
    serve({ review: review() });
    render(<App />);
    await waitForReading("a.rs");

    // Both ends of a bracket move are the first file of a block, so both land
    // on the band: moving by block and reading its context are the same act.
    fireEvent.keyDown(window, { key: "]" });
    await waitForScrollTo("second");

    fireEvent.keyDown(window, { key: "[" });
    await waitForScrollTo("first");
  });

  it("? opens the shortcut list and Escape closes it", async () => {
    serve({ review: review() });
    render(<App />);
    await waitForReading("a.rs");

    fireEvent.keyDown(window, { key: "?" });
    expect(screen.getByText("Keys")).toBeTruthy();

    fireEvent.keyDown(window, { key: "Escape" });
    expect(screen.queryByText("Keys")).toBeNull();
  });
});

describe("marking read", () => {
  it("; sends the current file to the backend", async () => {
    const calls = serve({ review: review() });

    render(<App />);
    await waitForReading("a.rs");

    fireEvent.keyDown(window, { key: ";" });
    await waitFor(() => expect(calls).toHaveLength(1));
    expect(calls[0]).toEqual({
      path: "src/a.rs",
      viewed: true,
      contentVersion: "displayed-blob",
    });
  });

  it("Space marks the file read, the way ; does", async () => {
    const calls = serve({ review: review() });

    render(<App />);
    await waitForReading("a.rs");

    fireEvent.keyDown(window, { key: " " });

    await waitFor(() => expect(calls).toHaveLength(1));
    expect(calls[0]).toEqual({
      path: "src/a.rs",
      viewed: true,
      contentVersion: "displayed-blob",
    });
  });

  it("moves to the next unread file when the reader clicks the checkbox", async () => {
    serve({ review: review() });
    let confirm!: () => void;

    const pending = new Promise<void>((resolve) => {
      confirm = resolve;
    });

    const save = api.setViewed;

    const mark = vi
      .spyOn(api, "setViewed")
      .mockImplementation(async (path, viewed, contentVersion) => {
        await pending;

        return save(path, viewed, contentVersion);
      });

    render(<App />);
    await waitForReading("a.rs");
    fireEvent.click(section("src/a.rs").querySelector(".markbox")!);
    await waitFor(() => expect(mark).toHaveBeenCalled());
    await waitForReading("b.rs");
    await waitForScrollTo("b.rs");
    await act(async () => {
      confirm();
    });
    expect(section("src/a.rs").dataset.done).toBe("true");
    expect(reading()).toBe("src/b.rs");
  });

  it("the checkbox toggles back off for a file already read", async () => {
    // Everything read, so the page lands on a file that is already ticked —
    // otherwise it would resume at the first unread one and the click would
    // be marking, not unmarking.
    const r = review();

    r.blocks.forEach((b) => b.files.forEach((f) => (f.viewed = true)));
    r.viewedFiles = 3;
    const calls = serve({ review: r });

    render(<App />);
    await waitForReading("a.rs");

    // Every file has a box now, so the click has to name which one.
    fireEvent.click(section("src/a.rs").querySelector(".markbox")!);
    await waitFor(() => expect(calls).toHaveLength(1));
    expect(calls[0].viewed).toBe(false);
  });
});

describe("a map behind the branch", () => {
  it("says how far behind it is and lists what it does not cover", async () => {
    serve({
      review: review({ commitsBehind: 2, unmapped: ["src/arrived_later.rs"] }),
    });

    render(<App />);
    await waitFor(() =>
      expect(screen.getByText(/2 commits behind/)).toBeTruthy(),
    );
    expect(screen.getByText("src/arrived_later.rs")).toBeTruthy();
  });
});

it("recovers the open review after the tunnel returns and offers a changed map in place", async () => {
  const previousPath = location.pathname;

  history.replaceState(null, "", "/r/repo/test");
  const stream = new EventTarget() as EventSource;

  vi.stubGlobal("SharedWorker", undefined);
  vi.stubGlobal(
    "EventSource",
    class {
      constructor() {
        return stream;
      }
    },
  );
  stream.close = vi.fn();

  const row = {
    id: "fixture",
    repo: "repo",
    key: "tree",
    alias: "test",
    root: "/repo",
    branch: "main",
    base: "main",
    available: true,
  };

  const catalog = () =>
    act(() => {
      stream.dispatchEvent(
        new MessageEvent("catalog", { data: JSON.stringify([row]) }),
      );
    });

  try {
    const state = { review: review() };

    serve(state);
    const readReview = vi.spyOn(api, "review");
    const comments = vi.spyOn(api, "comments");
    const github = vi.spyOn(api, "github");
    let refuseConfirmation!: (error: Error) => void;

    vi.spyOn(api, "setViewed").mockImplementation(
      () =>
        new Promise((_, reject) => {
          refuseConfirmation = reject;
        }),
    );
    render(<ReviewDirectory />);
    catalog();
    await waitForReading("a.rs");
    fireEvent.click(
      screen.getByRole("button", { name: "Mark as seen: src/a.rs" }),
    );
    await waitFor(() => expect(refuseConfirmation).toBeTypeOf("function"));
    fireEvent.keyDown(window, { key: "j" });
    await waitForScrollTo("b.rs");
    const pane = document.querySelector<HTMLElement>(".pane")!;

    pane.scrollTop = 135;
    act(() => {
      stream.onerror?.call(stream, new Event("error"));
    });
    expect(screen.getByText(/Connection to Farol interrupted/)).toBeTruthy();
    await act(async () => {
      refuseConfirmation(new Error("Connection lost"));
    });
    await screen.findByRole("button", { name: "Mark as seen: src/a.rs" });

    markViewed(state.review, "src/a.rs", true);
    markViewed(state.review, "src/b.rs", true);
    state.review.blocks.reverse();
    state.review.blocks[0].title = "Updated map title";

    const saved = comment({
      about: { kind: "block", slug: "first" },
      body: "Answer received during the outage",
    });

    comments.mockResolvedValue({
      files: {},
      lenses: {},
      blocks: { first: [saved] },
      drifted: [],
      unreadable: [],
      recipients: [],
      actionAgents: {},
      agent: null,
    });

    const looks = [
      readReview.mock.calls.length,
      comments.mock.calls.length,
      github.mock.calls.length,
    ];

    catalog();
    await screen.findByRole("button", { name: "Mark as unseen: src/a.rs" });
    await screen.findByText(saved.body);
    expect(github.mock.calls.length).toBe(looks[2] + 1);
    expect(screen.queryByText(/Connection to Farol interrupted/)).toBeNull();
    expect(
      screen.queryByRole("heading", { name: "Updated map title" }),
    ).toBeNull();
    expect(document.querySelector(".pane")).toBe(pane);
    expect(pane.scrollTop).toBe(135);
    expect(section("src/b.rs").querySelector(".diff")).toBeTruthy();
    expect(reading()).toBe("src/b.rs");
    catalog();
    expect([
      readReview.mock.calls.length,
      comments.mock.calls.length,
      github.mock.calls.length,
    ]).toEqual(looks.map((count) => count + 1));

    fireEvent.click(screen.getByRole("button", { name: "review updated" }));
    await screen.findByRole("heading", { name: "Updated map title" });
  } finally {
    history.replaceState(null, "", previousPath);
  }
});

describe("refreshing an open review", () => {
  function notifications() {
    return (kind = "map") => act(() => receiveNudge(kind));
  }

  function diff(content: string): FileDiff {
    return {
      ...emptyDiff,
      path: "src/a.rs",
      lineCount: 1,
      hunks: [
        {
          oldStart: 1,
          oldLines: 1,
          newStart: 1,
          newLines: 1,
          lines: [{ kind: "added", oldNumber: null, newNumber: 1, content }],
        },
      ],
    };
  }

  it.each([["head"], ["map"], ["head", "map"], ["map", "head"]])(
    "announces the reason without applying changes: %s %s",
    async (...kinds) => {
      const announce = notifications();

      serve({ review: review() });
      const reads = vi.spyOn(api, "review");

      render(<App />);
      await waitFor(() => expect(section("src/a.rs")).toBeTruthy());
      const before = reads.mock.calls.length;

      for (const kind of kinds) announce(kind);
      const label = kinds.includes("map") ? /new map/ : /branch changed/;

      expect(screen.getByRole("button", { name: label })).toBeTruthy();
      expect(reads.mock.calls.length).toBe(before);
      fireEvent.click(screen.getByRole("button", { name: label }));
      await waitFor(() =>
        expect(screen.queryByRole("button", { name: label })).toBeNull(),
      );
      expect(reads.mock.calls.length).toBeGreaterThan(before);
    },
  );

  it("offers a refresh after a stale mark and waits for another click on the replacement", async () => {
    const state = { review: review() };

    serve(state);
    const fetchReview = globalThis.fetch;
    const versions: string[] = [];

    vi.stubGlobal(
      "fetch",
      async (url: RequestInfo | URL, init?: RequestInit) => {
        if (String(url).endsWith("/viewed")) {
          const { contentVersion } = JSON.parse(String(init?.body));

          versions.push(contentVersion);
          if (contentVersion !== "new-blob")
            return new Response("Refresh the review before marking.", {
              status: 409,
            });
        }

        return fetchReview(url, init);
      },
    );
    render(<App />);
    await waitForReading("a.rs");
    state.review.blocks[0].files[0].contentVersion = "new-blob";
    fireEvent.click(
      screen.getByRole("button", { name: "Mark as seen: src/a.rs" }),
    );
    expect(
      await screen.findByText("Refresh the review before marking."),
    ).toBeTruthy();

    const refresh = await screen.findByRole("button", {
      name: "review updated",
    });

    await screen.findByRole("button", { name: "Mark as seen: src/a.rs" });
    fireEvent.click(refresh);
    await waitFor(() =>
      expect(
        screen.queryByRole("button", { name: "review updated" }),
      ).toBeNull(),
    );
    expect(versions).toEqual(["displayed-blob"]);
    fireEvent.click(
      screen.getByRole("button", { name: "Mark as seen: src/a.rs" }),
    );
    await waitFor(() =>
      expect(versions).toEqual(["displayed-blob", "new-blob"]),
    );
  });

  it("keeps refresh pending through a slow read and offers it again after a failure", async () => {
    serve({ review: review() });
    render(<App />);
    await waitForReading("a.rs");
    const announce = notifications();

    announce();
    let reject!: (error: Error) => void;

    const read = vi.spyOn(api, "review").mockImplementationOnce(
      () =>
        new Promise((_, fail) => {
          reject = fail;
        }),
    );

    const refresh = screen.getByRole("button", { name: /new map available/ });

    fireEvent.click(refresh);
    fireEvent.click(refresh);

    const pending = await screen.findByRole("button", {
      name: "Refreshing…",
      busy: true,
    });

    fireEvent.click(pending);
    expect(read).toHaveBeenCalledTimes(1);
    await act(async () => reject(new Error("Cannot read the map")));
    expect(
      (
        await screen.findByRole<HTMLButtonElement>("button", {
          name: /new map available/,
        })
      ).disabled,
    ).toBe(false);
  });

  it("holds the mode control until the selected mode is confirmed", async () => {
    serve({ review: review() });
    let finish!: () => void;

    const change = vi.spyOn(api, "chooseMode").mockImplementation(
      () =>
        new Promise((resolve) => {
          finish = () =>
            resolve({
              mode: "peer",
              reason: "chosen",
              allowsPending: true,
              revision: "peer-v1",
            });
        }),
    );

    const github = vi.spyOn(api, "github").mockResolvedValue(pull());

    render(<App />);

    const mode = await screen.findByRole("button", {
      name: /Mode: Self review/,
    });

    fireEvent.keyDown(mode, { key: "Enter" });
    fireEvent.click(
      await screen.findByRole("menuitem", { name: /Peer review/ }),
    );

    const pending = await screen.findByRole<HTMLButtonElement>("button", {
      name: "Switching mode…",
      busy: true,
    });

    expect(pending.disabled).toBe(true);
    fireEvent.click(pending);
    expect(change).toHaveBeenCalledTimes(1);
    await act(async () => finish());
    expect(
      (
        await screen.findByRole<HTMLButtonElement>("button", {
          name: /Mode: Peer review/,
        })
      ).disabled,
    ).toBe(false);
    expect(github).toHaveBeenCalledTimes(1);
  });

  it("refreshes already loaded diffs and comments while keeping the selected file", async () => {
    const announce = notifications();

    serve({ review: review() });
    const files = vi.spyOn(api, "file").mockResolvedValue(diff("OLD_CONTENT"));

    const comments = vi.spyOn(api, "comments").mockResolvedValue({
      files: {},
      lenses: {},
      blocks: {},
      drifted: [],
      unreadable: [],
      recipients: [],
      actionAgents: {},
      agent: null,
    });

    render(<App />);
    await waitFor(() =>
      expect(section("src/a.rs").textContent).toContain("OLD_CONTENT"),
    );
    const beforeComments = comments.mock.calls.length;
    const selected = reading();

    files.mockResolvedValue(diff("NEW_CONTENT"));
    announce();
    expect(section("src/a.rs").textContent).toContain("OLD_CONTENT");
    fireEvent.click(screen.getByRole("button", { name: /new map/ }));
    await waitFor(() =>
      expect(section("src/a.rs").textContent).toContain("NEW_CONTENT"),
    );
    expect(section("src/a.rs").textContent).not.toContain("OLD_CONTENT");
    expect(reading()).toBe(selected);
    expect(comments.mock.calls.length).toBeGreaterThan(beforeComments);
  });

  it("ignores an old diff response that arrives after the refresh", async () => {
    const announce = notifications();

    serve({ review: review() });
    let finish!: (value: FileDiff) => void;

    const pending = new Promise<FileDiff>((resolve) => {
      finish = resolve;
    });

    const files = vi.spyOn(api, "file").mockReturnValue(pending);

    render(<App />);
    await waitFor(() => expect(files).toHaveBeenCalled());
    files.mockResolvedValue(diff("CURRENT_CONTENT"));
    announce();
    fireEvent.click(screen.getByRole("button", { name: /new map/ }));
    await waitFor(() =>
      expect(section("src/a.rs").textContent).toContain("CURRENT_CONTENT"),
    );
    await act(async () => {
      finish(diff("LATE_OLD_CONTENT"));
    });
    expect(section("src/a.rs").textContent).not.toContain("LATE_OLD_CONTENT");
  });

  it("keeps loaded diffs when only a viewed checkbox changes", async () => {
    serve({ review: review() });

    const files = vi
      .spyOn(api, "file")
      .mockResolvedValue(diff("UNCHANGED_CONTENT"));

    render(<App />);
    await waitFor(() =>
      expect(section("src/b.rs").textContent).toContain("UNCHANGED_CONTENT"),
    );
    const fetched = files.mock.calls.length;

    fireEvent.click(section("src/a.rs").querySelector(".markbox")!);
    await waitFor(() => expect(reading()).toContain("b.rs"));
    expect(files.mock.calls.length).toBe(fetched);
  });
});

describe("a file with nothing to read", () => {
  it("says so instead of leaving the pane empty", async () => {
    // An empty diff area reads as a loading failure. A binary file has no
    // lines, and the reviewer needs to be told that rather than left guessing.
    vi.stubGlobal(
      "fetch",
      vi.fn(async (input: RequestInfo | URL) => {
        const url = String(input);
        const noComments = aside(url);

        if (noComments) return noComments;
        if (url.startsWith("/api/sessions/fixture/review")) {
          return new Response(JSON.stringify(review()), {
            headers: { "content-type": "application/json" },
          });
        }

        return new Response(
          JSON.stringify({ ...emptyDiff, path: "src/a.rs", binary: true }),
          {
            headers: { "content-type": "application/json" },
          },
        );
      }),
    );

    render(<App />);

    // Every file on the page reports the same stubbed diff, so the claim is
    // about the one under test rather than about the page.
    await waitFor(() =>
      expect(section("src/a.rs").textContent).toContain("Binary file"),
    );
  });
});

describe("the diff itself", () => {
  // Every file on the page is served the same stubbed diff, so each claim here
  // is scoped to one section rather than counted across the whole page.
  /** A file whose diff has one changed line, with context around it. */
  function withDiff(diff: object, over: Partial<FileView> = {}) {
    const r = review();

    r.blocks[0].files[0] = file("src/a.rs", over);
    vi.stubGlobal(
      "fetch",
      vi.fn(async (input: RequestInfo | URL) => {
        const url = String(input);
        const noComments = aside(url);

        if (noComments) return noComments;
        if (url.startsWith("/api/sessions/fixture/review")) {
          return new Response(JSON.stringify(r), {
            headers: { "content-type": "application/json" },
          });
        }

        return new Response(
          JSON.stringify({ ...emptyDiff, path: "src/a.rs", ...diff }),
          {
            headers: { "content-type": "application/json" },
          },
        );
      }),
    );
  }

  const oneChange = {
    hunks: [
      {
        oldStart: 19,
        oldLines: 3,
        newStart: 19,
        newLines: 3,
        lines: [
          { kind: "context", oldNumber: 19, newNumber: 19, content: "line 19" },
          {
            kind: "removed",
            oldNumber: 20,
            newNumber: null,
            content: "line 20",
          },
          { kind: "added", oldNumber: null, newNumber: 20, content: "CHANGED" },
          { kind: "context", oldNumber: 21, newNumber: 21, content: "line 21" },
        ],
      },
    ],
    additions: 1,
    deletions: 1,
  };

  it("marks added and removed lines apart from context", async () => {
    withDiff(oneChange);
    render(<App />);

    await waitFor(() =>
      expect(section("src/a.rs").querySelectorAll(".row").length).toBe(4),
    );
    expect(section("src/a.rs").querySelectorAll(".row.add").length).toBe(1);
    expect(section("src/a.rs").querySelectorAll(".row.del").length).toBe(1);
    expect(
      section("src/a.rs").querySelectorAll(".row:not(.add):not(.del)").length,
    ).toBe(2);
  });

  it("numbers a removed line by the side it still exists on", async () => {
    // An added line has no old number and a removed one has no new number;
    // showing a blank gutter would lose the reader's place.
    withDiff(oneChange);
    render(<App />);

    await waitFor(() =>
      expect(section("src/a.rs").querySelectorAll(".row").length).toBe(4),
    );

    const numbers = Array.from(
      section("src/a.rs").querySelectorAll(".row .ln"),
    ).map((n) => n.textContent);

    expect(numbers).toEqual(["19", "20", "20", "21"]);
  });

  it("shows the hunk header so the reader knows where they are in the file", async () => {
    withDiff(oneChange);
    render(<App />);

    await waitFor(() =>
      expect(section("src/a.rs").textContent).toContain("@@ -19,3 +19,3 @@"),
    );
  });

  it("puts a line note against the line it was written about", async () => {
    // The note belongs beside its code. Rendering it anywhere else is the same
    // as not having written it.
    withDiff(oneChange, {
      lineNotes: [{ from: 20, to: 20, text: "this is the actual fix" }],
    });
    render(<App />);

    const note = await screen.findByText(/this is the actual fix/);
    const row = note.closest("div")?.previousElementSibling;

    expect(row?.textContent).toContain("CHANGED");
  });

  it("leaves a note off the lines it does not belong to", async () => {
    withDiff(oneChange, {
      lineNotes: [{ from: 99, to: 99, text: "about somewhere else" }],
    });
    render(<App />);

    await waitFor(() =>
      expect(section("src/a.rs").querySelectorAll(".row").length).toBe(4),
    );
    expect(section("src/a.rs").querySelectorAll(".note").length).toBe(0);
  });
});

describe("open and closed", () => {
  it("lands on the next file when marking read crosses a block boundary", async () => {
    // Ticking the last file of a block moves to the first of the next, which
    // is exactly where the band is. This is where a reader meets most of them.
    const r = review();

    r.blocks[0].files[0].viewed = true; // a.rs read, so b.rs is the one left
    serve({ review: r });
    render(<App />);
    await waitForReading("b.rs");

    fireEvent.keyDown(window, { key: ";" });

    await waitForScrollTo("c.rs");
    expect(reading()).toContain("c.rs");
  });

  it("folds a file that has been read, and leaves the header", async () => {
    // Read means done. The files still to read should not be buried under it.
    const r = review();

    r.blocks[0].files[0].viewed = true;
    r.viewedFiles = 1;
    serve({ review: r });

    render(<App />);
    await waitForReading("b.rs");

    expect(section("src/a.rs").textContent).toContain("a.rs");
    // Waited for, not asserted on the spot: the diff arrives from a fetch, and
    // the reading marker this test waited on says nothing about that.
    await waitFor(() =>
      expect(section("src/b.rs").querySelector(".diff")).toBeTruthy(),
    );
    expect(section("src/a.rs").querySelector(".diff")).toBeNull();
  });

  it("opens a folded file when the reader asks for it", async () => {
    const r = review();

    r.blocks[0].files[0].viewed = true;
    r.viewedFiles = 1;
    serve({ review: r });

    render(<App />);
    await waitForReading("b.rs");

    fireEvent.click(section("src/a.rs").querySelector(".fold")!);

    await waitFor(() =>
      expect(section("src/a.rs").querySelector(".diff")).toBeTruthy(),
    );
  });

  it("opens a folded file when it is picked in the sidebar", async () => {
    // Being taken to a file that stayed folded away would look like arriving
    // nowhere.
    const r = review();

    r.blocks[0].files[0].viewed = true;
    r.viewedFiles = 1;
    serve({ review: r });

    render(<App />);
    await waitForReading("b.rs");

    const target = Array.from(document.querySelectorAll(".fileitem")).find(
      (b) => b.textContent?.includes("a.rs"),
    );

    fireEvent.click(target!);

    await waitFor(() =>
      expect(section("src/a.rs").querySelector(".diff")).toBeTruthy(),
    );
  });

  it("opens a file the map left folded when it is picked in the sidebar", async () => {
    // Picked by name, it is a file the reader wants to see, even one whose
    // lenses stand in for it.
    const r = review();

    r.blocks[0].files[0].folded = true;
    serve({ review: r });

    render(<App />);
    await waitForReading("a.rs");
    expect(section("src/a.rs").querySelector(".diff")).toBeNull();

    const target = Array.from(document.querySelectorAll(".fileitem")).find(
      (b) => b.textContent?.includes("a.rs"),
    );

    fireEvent.click(target!);

    await waitFor(() =>
      expect(section("src/a.rs").querySelector(".diff")).toBeTruthy(),
    );
  });

  it("ticks a file from its mark in the sidebar without folding it or moving on", async () => {
    // Marking from the page folds the file and goes to the next; from the
    // sidebar it is a tick and nothing more.
    const calls = serve({ review: review() });

    render(<App />);
    await waitForReading("a.rs");
    await waitFor(() =>
      expect(section("src/a.rs").querySelector(".diff")).toBeTruthy(),
    );

    fireEvent.click(
      screen.getByRole("button", { name: "Mark as seen: src/a.rs" }),
    );

    await waitFor(() =>
      expect(calls).toEqual([
        { path: "src/a.rs", viewed: true, contentVersion: "displayed-blob" },
      ]),
    );
    await waitFor(() =>
      expect(
        screen.getByRole("button", { name: "Mark as unseen: src/a.rs" }),
      ).toBeTruthy(),
    );
    expect(section("src/a.rs").querySelector(".diff")).toBeTruthy();
    expect(document.querySelector(".pane")?.getAttribute("data-current")).toBe(
      "src/a.rs",
    );
  });

  it.each(["saved", "refused"])(
    "advances before a read mark is %s and keeps later navigation",
    async (outcome) => {
      const state = review();

      serve({ review: state });
      let finish!: () => void;

      vi.spyOn(api, "setViewed").mockImplementation(
        (path, viewed) =>
          new Promise<ReviewView>((resolve, reject) => {
            finish = () => {
              if (outcome === "refused")
                return reject(new Error("Could not save the mark"));
              markViewed(state, path, viewed);
              resolve({ ...state, firstUnread: firstUnread(state) });
            };
          }),
      );
      render(<App />);
      await waitForReading("a.rs");

      fireEvent.keyDown(window, { key: ";" });
      await waitForScrollTo("b.rs");
      fireEvent.keyDown(window, { key: "j" });
      await waitForScrollTo("c.rs");

      await act(async () => {
        finish();
      });
      expect(reading()).toContain("c.rs");
      expect(scrolls.at(-1)).toContain("c.rs");
    },
  );

  it.each(["pane", "keyboard", "sidebar"])(
    "updates file coverage immediately for the %s gesture and rolls it back on refusal",
    async (source) => {
      const summary = lens({
        id: "summary",
        title: "Summary",
        key: "block:core:summary",
        target: { kind: "block", slug: "core" },
      });

      const paths = Array.from({ length: 12 }, (_, i) =>
        fileView({
          path: `file-${i}.rs`,
          missingBlockLenses: ["summary"],
          folded: true,
        }),
      );

      const state = reviewOf([
        block("core", paths, { lenses: [summary] }),
        block("next", ["remaining.rs"]),
      ]);

      serve({ review: state });
      let reject!: (error: Error) => void;

      const save = vi.spyOn(api, "seeLens").mockImplementation(
        () =>
          new Promise((_, no) => {
            reject = no;
          }),
      );

      const markFile = vi.spyOn(api, "setViewed");

      render(<App />);
      await waitForReading("file-0.rs");

      if (source === "sidebar") {
        fireEvent.click(screen.getByRole("button", { name: "file-0.rs" }));
        await waitFor(() =>
          expect(section("file-0.rs").querySelector(".diff")).toBeTruthy(),
        );
        fireEvent.click(
          screen.getByRole("button", { name: "Mark as seen: Summary" }),
        );
      } else if (source === "keyboard") {
        fireEvent.click(screen.getByRole("button", { name: "Summary" }));
        fireEvent.keyDown(window, { key: ";" });
      } else {
        fireEvent.click(
          screen.getByRole("checkbox", { name: "Mark Summary as seen" }),
        );
      }
      await waitFor(() => expect(save).toHaveBeenCalledTimes(1));
      expect(
        paths.every((file) => section(file.path).dataset.done === "true"),
      ).toBe(true);
      expect(
        screen.getByRole("progressbar", { name: "12 of 13 files seen" }),
      ).toBeTruthy();
      expect(section("remaining.rs").dataset.done).toBeUndefined();
      if (source === "sidebar") {
        expect(reading()).toBe("file-0.rs");
        expect(section("file-0.rs").querySelector(".diff")).toBeTruthy();
      } else {
        await waitForScrollTo("remaining.rs");
        expect(reading()).toBe("remaining.rs");
      }
      expect(save).toHaveBeenCalledOnce();
      expect(markFile).not.toHaveBeenCalled();
      const position = reading();

      await act(async () => reject(new Error("Mark refused")));
      await waitFor(() =>
        expect(
          paths.every((file) => section(file.path).dataset.done !== "true"),
        ).toBe(true),
      );
      expect(
        screen.getByRole("progressbar", { name: "0 of 13 files seen" }),
      ).toBeTruthy();
      expect(reading()).toBe(position);
      if (source === "sidebar")
        expect(section("file-0.rs").querySelector(".diff")).toBeTruthy();
    },
  );

  it("keeps the next file selected when a late lens confirmation arrives at the same scroll position", async () => {
    const summary = lens({
      id: "summary",
      key: "block:first:summary",
      target: { kind: "block", slug: "first" },
    });

    const state = review();

    state.blocks[0].lenses = [summary];
    serve({ review: state });
    let confirm!: () => void;

    vi.spyOn(api, "seeLens").mockImplementation(
      () =>
        new Promise((resolve) => {
          confirm = () => {
            const first = {
              ...state.blocks[0],
              lenses: [{ ...summary, seen: true }],
            };

            resolve(
              reviewOf([first, ...state.blocks.slice(1)], {
                progressRevision: "confirmed",
              }),
            );
          };
        }),
    );
    render(<App />);

    const check = await screen.findByRole("checkbox", {
      name: "Mark summary as seen",
    });

    fireEvent.click(check);
    await waitForScrollTo("a.rs");
    expect(reading()).toBe("src/a.rs");

    // The block intro is still visible above its first file at the landing position.
    const pane = document.querySelector<HTMLElement>(".pane")!;

    vi.spyOn(pane, "getBoundingClientRect").mockReturnValue(
      new DOMRect(0, 0, 600, 400),
    );
    vi.spyOn(
      check.closest("section")!,
      "getBoundingClientRect",
    ).mockReturnValue(new DOMRect(0, 60, 600, 80));
    vi.spyOn(section("src/a.rs"), "getBoundingClientRect").mockReturnValue(
      new DOMRect(0, 160, 600, 400),
    );
    vi.spyOn(Date, "now").mockReturnValue(Date.now() + 1000);
    await act(async () => {
      confirm();
      await new Promise(requestAnimationFrame);
    });
    expect(reading()).toBe("src/a.rs");

    fireEvent.scroll(pane);
    await waitForReading("lens:block:first:summary");
  });

  it("scrolls past a lens as soon as its check is clicked", async () => {
    const overview = lens();

    serve({ review: review({ lenses: [overview] }) });
    let finish!: () => void;

    vi.spyOn(api, "seeLens").mockImplementation(
      () =>
        new Promise<ReviewView>((resolve) => {
          finish = () => {
            resolve(review({ lenses: [{ ...overview, seen: true }] }));
          };
        }),
    );
    render(<App />);

    const check = await screen.findByRole("checkbox", {
      name: "Mark overview as seen",
    });

    fireEvent.click(check);
    await waitForScrollTo("a.rs");
    expect(reading()).toBe("src/a.rs");
    fireEvent.keyDown(window, { key: "j" });
    await waitForScrollTo("b.rs");

    await act(async () => {
      finish();
    });
    expect(reading()).toBe("src/b.rs");
  });

  it("folds a file the moment it is marked read", async () => {
    serve({ review: review() });
    render(<App />);
    await waitForReading("a.rs");

    fireEvent.keyDown(window, { key: ";" });

    await waitFor(() =>
      expect(section("src/a.rs").querySelector(".diff")).toBeNull(),
    );
  });
});

describe("light and dark", () => {
  it("puts the choice on the root element, which is what the stylesheet reads", async () => {
    serve({ review: review() });
    render(<App />);
    await waitForReading("a.rs");

    const before = document.documentElement.dataset.theme;

    fireEvent.click(screen.getByTitle(/Switch to the/));

    await waitFor(() =>
      expect(document.documentElement.dataset.theme).not.toBe(before),
    );
    expect(localStorage.getItem("farol:theme")).toBe(
      document.documentElement.dataset.theme,
    );
  });
});

describe("threads the diff no longer reaches", () => {
  it("sit at the end of their file's block, or in a block of their own at the end", async () => {
    // The agent's fix for a thread is often what moves its lines. Dropped, the
    // conversation would vanish with the answer on its way.
    serve({ review: review() });
    vi.spyOn(api, "comments").mockResolvedValue({
      files: {},
      lenses: {},
      blocks: {},
      drifted: [
        comment({ id: "moved", path: "src/a.rs", body: "Why this order?" }),
        comment({
          id: "gone",
          path: "src/gone.rs",
          body: "Where did this go?",
        }),
      ],
      unreadable: [],
      recipients: [],
      actionAgents: {},
      agent: null,
    });
    render(<App />);

    const moved = await screen.findByText("Why this order?");
    const lastOfFirst = section("src/b.rs");
    const secondBand = document.querySelector('[data-block="second"]')!;

    expect(
      lastOfFirst.compareDocumentPosition(moved) &
        Node.DOCUMENT_POSITION_FOLLOWING,
    ).toBeTruthy();
    expect(
      moved.compareDocumentPosition(secondBand) &
        Node.DOCUMENT_POSITION_FOLLOWING,
    ).toBeTruthy();

    const own = screen
      .getByText("Threads on something no longer in the review")
      .closest("section")!;

    expect(within(own).getByText("Where did this go?")).toBeTruthy();
    expect(within(own).queryByText("Why this order?")).toBeNull();
  });
});

describe("a long review", () => {
  it("asks for one diff per file, and only for the files on the page", async () => {
    // The pane is one page now. Fetching every diff up front would mean a
    // hundred requests before a branch of a hundred files showed anything.
    const asked: string[] = [];

    vi.stubGlobal(
      "fetch",
      vi.fn(async (input: RequestInfo | URL) => {
        const url = String(input);
        const noComments = aside(url);

        if (noComments) return noComments;
        if (url.startsWith("/api/sessions/fixture/review")) {
          return new Response(JSON.stringify(review()), {
            headers: { "content-type": "application/json" },
          });
        }
        asked.push(new URL(url, "http://x").searchParams.get("path") ?? "");

        return new Response(JSON.stringify(emptyDiff), {
          headers: { "content-type": "application/json" },
        });
      }),
    );

    render(<App />);

    await waitFor(() => expect(asked).toHaveLength(3));
    expect(new Set(asked).size).toBe(3);
  });

  it("holds a big file back until it is asked for", async () => {
    // Thousands of changed lines cost everyone below them, and nobody scrolls
    // through a generated file. The header and the prose still show.
    const r = review();

    r.blocks[0].files[0] = file("src/a.rs", { additions: 900, deletions: 400 });
    const asked: string[] = [];

    vi.stubGlobal(
      "fetch",
      vi.fn(async (input: RequestInfo | URL) => {
        const url = String(input);
        const noComments = aside(url);

        if (noComments) return noComments;
        if (url.startsWith("/api/sessions/fixture/review")) {
          return new Response(JSON.stringify(r), {
            headers: { "content-type": "application/json" },
          });
        }
        asked.push(new URL(url, "http://x").searchParams.get("path") ?? "");

        return new Response(JSON.stringify(emptyDiff), {
          headers: { "content-type": "application/json" },
        });
      }),
    );

    render(<App />);
    await waitFor(() => expect(asked).toContain("src/b.rs"));

    expect(asked).not.toContain("src/a.rs");
    expect(section("src/a.rs").textContent).toContain("1300 changed lines");

    fireEvent.click(section("src/a.rs").querySelector(".heavy button")!);

    await waitFor(() => expect(asked).toContain("src/a.rs"));
  });

  it("holds a deleted file back the same way, whatever its size", async () => {
    // A deleted file is a screenful of red that says one thing, and the line
    // says it without the scrolling.
    const r = review();

    r.blocks[0].files[0] = file("src/a.rs", {
      status: "deleted",
      additions: 0,
      deletions: 30,
    });
    const asked: string[] = [];

    vi.stubGlobal(
      "fetch",
      vi.fn(async (input: RequestInfo | URL) => {
        const url = String(input);
        const noComments = aside(url);

        if (noComments) return noComments;
        if (url.startsWith("/api/sessions/fixture/review")) {
          return new Response(JSON.stringify(r), {
            headers: { "content-type": "application/json" },
          });
        }
        asked.push(new URL(url, "http://x").searchParams.get("path") ?? "");

        return new Response(JSON.stringify(emptyDiff), {
          headers: { "content-type": "application/json" },
        });
      }),
    );

    render(<App />);
    await waitFor(() => expect(asked).toContain("src/b.rs"));

    expect(asked).not.toContain("src/a.rs");
    expect(section("src/a.rs").textContent).toContain("File deleted.");
    expect(section("src/a.rs").textContent).toContain(
      "Show the 30 removed lines",
    );

    fireEvent.click(section("src/a.rs").querySelector(".heavy button")!);

    await waitFor(() => expect(asked).toContain("src/a.rs"));
  });
});

it("shows a saved question while delivery is pending and resends the same thread after a failure", async () => {
  serve({ review: review() });

  const saved = comment({
    about: { kind: "block", slug: "first" },
    body: "Why this order?",
  });

  const empty = {
    files: {},
    blocks: {},
    lenses: {},
    drifted: [],
    unreadable: [],
    agent: "Codex",
    recipients: [],
    actionAgents: {},
  };

  const lists = vi
    .spyOn(api, "comments")
    .mockResolvedValueOnce(empty)
    .mockResolvedValue({ ...empty, blocks: { first: [saved] } });

  const github = vi
    .spyOn(api, "github")
    .mockImplementation(() => new Promise(() => {}));

  let confirm!: () => void;

  const create = vi.spyOn(api, "addComment").mockImplementation(
    () =>
      new Promise((resolve) => {
        confirm = () => resolve(saved);
      }),
  );

  let fail!: (reason: Error) => void;

  const send = vi
    .spyOn(api, "sendComment")
    .mockImplementationOnce(
      () =>
        new Promise((_, reject) => {
          fail = reject;
        }),
    )
    .mockResolvedValue({ ...empty, blocks: { first: [saved] } });

  render(<App />);
  await waitForReading("a.rs");

  const block = within(
    document.querySelector<HTMLElement>('[data-block="first"]')!,
  );

  fireEvent.click(block.getByRole("button", { name: "Discuss with AI" }));
  fireEvent.change(block.getByRole("textbox"), {
    target: { value: saved.body },
  });
  const ask = await block.findByRole("button", { name: "Send to Codex" });

  fireEvent.click(ask);
  fireEvent.click(ask);
  await block.findByRole("button", { name: "Sending…", busy: true });
  expect(block.getByRole<HTMLTextAreaElement>("textbox").disabled).toBe(true);
  expect(create).toHaveBeenCalledOnce();
  expect(send).not.toHaveBeenCalled();
  await act(async () => confirm());

  expect(await block.findByText(saved.body)).toBeTruthy();
  expect(await block.findByText("Sending…")).toBeTruthy();
  expect(block.queryByRole("textbox")).toBeNull();
  expect(lists).toHaveBeenCalledTimes(1);
  await act(async () => {
    fail(new Error("Agent unavailable"));
  });
  expect(await screen.findByText("Agent unavailable")).toBeTruthy();
  fireEvent.click(block.getByRole("button", { name: "Send to Codex" }));
  await waitFor(() =>
    expect(send.mock.calls).toEqual([[saved.id], [saved.id]]),
  );
  expect(create).toHaveBeenCalledTimes(1);
  expect(block.getAllByText(saved.body)).toHaveLength(1);

  await act(async () => receiveNudge("comments"));
  expect(github).toHaveBeenCalledTimes(1);
});

describe("a comment file that cannot be read", () => {
  it("is said out loud, because the comment stops rendering either way", async () => {
    // Somebody opens the markdown and breaks the header. The comment vanishes
    // from the page, and silence about it reads as never having written it.
    vi.stubGlobal(
      "fetch",
      vi.fn(async (input: RequestInfo | URL) => {
        const url = String(input);

        if (url.startsWith("/api/sessions/fixture/comments")) {
          return new Response(
            JSON.stringify({
              files: {},
              lenses: {},
              blocks: {},
              drifted: [],
              unreadable: [
                {
                  file: ".git/farol/feature-x/comments/18cb-3731.md",
                  about: null,
                  excerpt: "Por que essa ordem?",
                  why: "its header is gone, so nothing says where it belongs",
                },
              ],
            }),
            { headers: { "content-type": "application/json" } },
          );
        }
        const supporting = aside(url);

        if (supporting) return supporting;
        if (url.startsWith("/api/sessions/fixture/review")) {
          return new Response(JSON.stringify(review()), {
            headers: { "content-type": "application/json" },
          });
        }

        return new Response(JSON.stringify(emptyDiff), {
          headers: { "content-type": "application/json" },
        });
      }),
    );

    render(<App />);

    const chip = await waitFor(() => {
      const found = document.querySelector(".unreadable");

      expect(found).toBeTruthy();

      return found!;
    });

    expect(chip.textContent).toContain("1 comment unreadable");

    // The detail is a hover away. Known by what the reviewer wrote, since the
    // header no longer says which file it was about — and the file to open
    // comes with it, because that is the fix.
    fireEvent.pointerEnter(chip);
    fireEvent.focus(chip);
    const detail = await screen.findByRole("tooltip");

    expect(detail.textContent).toContain('"Por que essa ordem?"');
    expect(detail.textContent).toContain("header is gone");
    expect(detail.textContent).toContain("18cb-3731.md");
  });
});

describe("when the backend fails", () => {
  /** The review itself refuses: there is nothing to draw a page around. */
  function serveNoReview() {
    vi.stubGlobal(
      "fetch",
      vi.fn(async (input: RequestInfo | URL) => {
        const url = String(input);
        const noComments = aside(url);

        if (noComments) return noComments;

        return new Response("the store is unreadable", { status: 400 });
      }),
    );
  }

  /** The review loads and one file in it does not. `broken` is flipped by the
   * tests that press the button, which is the whole point of having one: the
   * thing that failed can come back without reloading the page. */
  function serveOneBrokenFile() {
    const state = { broken: true, pending: Promise.resolve() };

    vi.stubGlobal(
      "fetch",
      vi.fn(async (input: RequestInfo | URL) => {
        const url = String(input);
        const noComments = aside(url);

        if (noComments) return noComments;
        if (url.startsWith("/api/sessions/fixture/review")) {
          return new Response(JSON.stringify(review()), {
            headers: { "content-type": "application/json" },
          });
        }
        const path = new URL(url, "http://x").searchParams.get("path") ?? "";

        if (path === "src/b.rs") await state.pending;
        if (path === "src/b.rs" && state.broken) {
          return new Response("git could not read 'src/b.rs'", { status: 500 });
        }

        return new Response(JSON.stringify({ ...emptyDiff, path }), {
          headers: { "content-type": "application/json" },
        });
      }),
    );

    return state;
  }

  /** How many times the page has asked for one file's diff. */
  function asksFor(path: string): number {
    return vi
      .mocked(fetch)
      .mock.calls.filter((call) =>
        String(call[0]).startsWith(
          `/api/sessions/fixture/file?path=${encodeURIComponent(path)}`,
        ),
      ).length;
  }

  it("says why the review could not be loaded instead of showing an empty page", async () => {
    // An empty screen reads as "nothing to review", which is the opposite of
    // what happened.
    serveNoReview();
    render(<App />);

    expect(await screen.findByText(/unreadable/)).toBeTruthy();
  });

  it("says why a file could not be loaded, where that file is", async () => {
    // In the section rather than in the box over the review: an indefinite
    // "Loading diff…" under a message that does not name a file leaves the
    // reader watching a request that ended.
    serveOneBrokenFile();
    render(<App />);
    await waitForReading("a.rs");

    const broken = section("src/b.rs");

    expect((await within(broken).findByRole("alert")).textContent).toContain(
      "git could not read",
    );
    expect(broken.querySelector(".loading")).toBeNull();

    // The rest of the page is untouched: the file beside it has its diff, the
    // blocks are still announced, and the reader is still where they were.
    expect(section("src/a.rs").querySelector(".loading")).toBeNull();
    expect(section("src/a.rs").querySelector("[role=alert]")).toBeNull();
    expect(currentBlock()).toBe("The change itself");
    expect(reading()).toContain("a.rs");
  });

  it("does not ask for a failed file again on its own", async () => {
    // Every draw watches the sections again, so a failure the page is free to
    // re-request is one it re-requests on every keystroke.
    serveOneBrokenFile();
    render(<App />);
    await waitForReading("a.rs");
    await within(section("src/b.rs")).findByRole("alert");
    expect(asksFor("src/b.rs")).toBe(1);

    fireEvent.keyDown(window, { key: "j" });
    await waitForScrollTo("b.rs");

    expect(asksFor("src/b.rs")).toBe(1);
  });

  it("asks again for that file alone when the reader presses the button", async () => {
    const backend = serveOneBrokenFile();

    render(<App />);
    await waitForReading("a.rs");
    await within(section("src/b.rs")).findByRole("alert");
    const asksForA = asksFor("src/a.rs");

    backend.broken = false;
    let finish!: () => void;

    backend.pending = new Promise((resolve) => {
      finish = resolve;
    });
    fireEvent.click(
      within(section("src/b.rs")).getByRole("button", { name: "Try again" }),
    );

    // Loading again while the second attempt is in the air, and the diff in
    // its place once it lands.
    await waitFor(() =>
      expect(section("src/b.rs").querySelector(".loading")).toBeTruthy(),
    );
    finish();
    await waitFor(() =>
      expect(section("src/b.rs").querySelector(".loading")).toBeNull(),
    );
    expect(section("src/b.rs").querySelector("[role=alert]")).toBeNull();
    expect(asksFor("src/b.rs")).toBe(2);
    expect(asksFor("src/a.rs")).toBe(asksForA);
  });

  it("says so again when the second attempt fails too", async () => {
    serveOneBrokenFile();
    render(<App />);
    await waitForReading("a.rs");
    await within(section("src/b.rs")).findByRole("alert");

    fireEvent.click(
      within(section("src/b.rs")).getByRole("button", { name: "Try again" }),
    );
    await waitFor(() => expect(asksFor("src/b.rs")).toBe(2));

    expect(
      (await within(section("src/b.rs")).findByRole("alert")).textContent,
    ).toContain("git could not read");
    expect(section("src/b.rs").querySelector(".loading")).toBeNull();
  });
});

describe("a file with a note", () => {
  it("carries why in the tooltip, so it can be read without leaving the list", async () => {
    const r = review();

    r.blocks[0].files[0] = file("src/a.rs", { note: "the whole retry rule" });
    serve({ review: r });
    render(<App />);

    await waitForReading("a.rs");
    fireEvent.focus(screen.getByRole("button", { name: "src/a.rs" }));

    expect((await screen.findByRole("tooltip")).textContent).toContain(
      "the whole retry rule",
    );
  });
});

describe("the help panel", () => {
  it("opens on ? and lists the keys", async () => {
    serve({ review: review() });
    render(<App />);
    await waitForReading("a.rs");

    fireEvent.keyDown(window, { key: "?" });

    expect(await screen.findByText("Keys")).toBeTruthy();
  });

  it("closes on escape, and stays open when the card itself is clicked", async () => {
    serve({ review: review() });
    render(<App />);
    await waitForReading("a.rs");
    fireEvent.keyDown(window, { key: "?" });
    await screen.findByText("Keys");

    fireEvent.click(document.querySelector(".help-card")!);
    expect(screen.queryByText("Keys")).toBeTruthy();

    fireEvent.keyDown(document.querySelector(".help-card")!, { key: "Escape" });
    await waitFor(() => expect(screen.queryByText("Keys")).toBeNull());
  });

  it("is announced as a dialog rather than a floating box of text", async () => {
    // Screen readers get a named dialog and the focus is trapped inside it —
    // both of which the hand-rolled modal it replaced did not do.
    serve({ review: review() });
    render(<App />);
    await waitForReading("a.rs");

    fireEvent.keyDown(window, { key: "?" });

    const dialog = await screen.findByRole("dialog");

    expect(dialog.textContent).toContain("Keys");
  });
});

describe("the sidebar", () => {
  it("moves the reader to the file that was clicked", async () => {
    // The keyboard is the fast path, but the sidebar is how you jump to a
    // file you spotted further down.
    serve({ review: review() });
    render(<App />);
    await waitForReading("a.rs");

    const target = Array.from(document.querySelectorAll(".fileitem")).find(
      (b) => b.textContent?.includes("c.rs"),
    );

    fireEvent.click(target!);

    await waitForScrollTo("c.rs");
    expect(reading()).toContain("c.rs");
  });

  it("marks the file being read so the reader can see where they are", async () => {
    serve({ review: review() });
    render(<App />);
    await waitForReading("a.rs");

    const marked = document.querySelector('.fileitem[aria-current="true"]');

    expect(marked?.textContent).toContain("a.rs");
  });
});

describe("a comparison the map has outlived", () => {
  it("says there is nothing to read and asks for no diffs", async () => {
    // The branch was merged, so the base moved and the diff is empty. The
    // server already dropped the blocks along with their files; what must not
    // happen here is a page of sections asking for diffs this same server
    // refuses, which is what left it on "Loading diff…".
    serve({ review: review({ blocks: [], totalFiles: 0 }) });

    render(<App />);
    await screen.findByText("No changes in this comparison.");

    expect(document.querySelectorAll(".filesection")).toHaveLength(0);
    expect(screen.queryByText("Loading diff…")).toBeNull();
    const asked = vi.mocked(fetch).mock.calls.map(([url]) => String(url));

    expect(
      asked.filter((u) => u.startsWith("/api/sessions/fixture/file")),
    ).toEqual([]);
  });
});

describe("hiding the sidebar", () => {
  it("goes away on the button and comes back on the key, both ways round", async () => {
    // The sidebar is the only chrome that costs width, and a split diff on a
    // laptop wants it back. Whatever hides it has to unhide it, or the reader
    // is left with a review they cannot navigate.
    serve({ review: review() });
    render(<App />);
    await waitForReading("a.rs");

    const button = () => screen.getByTitle(/the sidebar —/);

    expect(document.querySelector(".sidebar")).toBeTruthy();

    const bar = () => document.querySelector(".keybar")?.textContent ?? "";

    expect(bar()).toContain("hide sidebar");

    fireEvent.click(button());
    await waitFor(() => expect(document.querySelector(".sidebar")).toBeNull());

    // The key bar says what the key will do now, not what it did last time.
    expect(bar()).toContain("show sidebar");

    fireEvent.keyDown(window, { key: "b", metaKey: true });
    await waitFor(() =>
      expect(document.querySelector(".sidebar")).toBeTruthy(),
    );

    // Ctrl for the reader who is not on a Mac, and it is still a toggle.
    fireEvent.keyDown(window, { key: "b", ctrlKey: true });
    await waitFor(() => expect(document.querySelector(".sidebar")).toBeNull());
  });

  it("leaves the unmodified b alone, so typing never hides it", async () => {
    // Every other key here is bare, and b is one keystroke away from j and n.
    serve({ review: review() });
    render(<App />);
    await waitForReading("a.rs");

    fireEvent.keyDown(window, { key: "b" });
    expect(document.querySelector(".sidebar")).toBeTruthy();
  });
});

describe("the sidebar on a screen too narrow to hold it", () => {
  it("starts folded away, so the review opens on the code and not on its index", async () => {
    // 19rem of chrome on a 390px screen leaves the diff a word per line. The
    // list is a keystroke away; the code is what the reader came for.
    screenIs(390);
    serve({ review: review() });
    render(<App />);
    await waitForReading("a.rs");

    expect(document.querySelector(".sidebar")).toBeNull();
    expect(document.querySelector(".keybar")?.textContent).toContain(
      "show sidebar",
    );
  });

  it("goes away again once a file has been picked, handing focus back to the button", async () => {
    // Above the code, the sidebar is in the way of the file it was used to
    // reach — and the row that was clicked goes with it, so focus has to be
    // put somewhere rather than dropped on the document.
    screenIs(390);
    serve({ review: review() });
    render(<App />);
    await waitForReading("a.rs");

    const button = screen.getByTitle(/the sidebar —/);

    fireEvent.click(button);
    await waitFor(() =>
      expect(document.querySelector(".sidebar")).toBeTruthy(),
    );

    const row = screen.getByRole("button", { name: "src/c.rs" });

    row.focus();
    fireEvent.click(row);

    await waitFor(() => expect(document.querySelector(".sidebar")).toBeNull());
    expect(reading()).toContain("c.rs");
    expect(document.activeElement).toBe(screen.getByTitle(/the sidebar —/));
  });

  it("hands focus back when the key takes it out from under the reader", async () => {
    screenIs(390);
    serve({ review: review() });
    render(<App />);
    await waitForReading("a.rs");

    fireEvent.click(screen.getByTitle(/the sidebar —/));
    await waitFor(() =>
      expect(document.querySelector(".sidebar")).toBeTruthy(),
    );

    screen.getByRole("button", { name: "src/c.rs" }).focus();
    fireEvent.keyDown(window, { key: "b", metaKey: true });

    await waitFor(() => expect(document.querySelector(".sidebar")).toBeNull());
    expect(document.activeElement).toBe(screen.getByTitle(/the sidebar —/));
  });

  it("stays where it is when a file is picked beside the code", async () => {
    // The other half of the same rule: having picked a file is no reason to
    // lose the list it was picked from when the list costs nothing.
    screenIs(1440);
    serve({ review: review() });
    render(<App />);
    await waitForReading("a.rs");

    const row = screen.getByRole("button", { name: "src/c.rs" });

    row.focus();
    fireEvent.click(row);

    await waitForScrollTo("c.rs");
    expect(document.querySelector(".sidebar")).toBeTruthy();
    expect(document.activeElement).toBe(row);
  });

  it("is decided again when the window crosses the width, and the reading survives it", async () => {
    // Dragging a window narrow would otherwise leave the column sitting on top
    // of the code it was beside. What the reader has done does not move with
    // it: the file they are on and the files they have read are the review's,
    // not the layout's.
    const drag = screenIs(1440);

    serve({
      review: review({
        viewedFiles: 1,
        blocks: [
          {
            slug: "first",
            title: "The change itself",
            context: "why it exists",
            lenses: [],
            files: [file("src/a.rs", { viewed: true }), file("src/b.rs")],
            totalFiles: 2,
            viewedFiles: 1,
          },
          {
            slug: "second",
            title: "The wiring",
            context: "",
            lenses: [],
            files: [file("src/c.rs")],
            totalFiles: 1,
            viewedFiles: 0,
          },
        ],
      }),
    });
    render(<App />);
    await waitForReading("b.rs");

    expect(document.querySelector(".sidebar")).toBeTruthy();

    drag(390);
    await waitFor(() => expect(document.querySelector(".sidebar")).toBeNull());
    expect(reading()).toContain("b.rs");

    drag(1440);
    await waitFor(() =>
      expect(document.querySelector(".sidebar")).toBeTruthy(),
    );
    expect(reading()).toContain("b.rs");
    expect(
      document.querySelector('.fileitem[data-seen="true"]')?.textContent,
    ).toContain("a.rs");
  });
});

describe("the key bar on a screen too narrow to print it", () => {
  it("offers the keys as a button rather than a run of chips cut off mid-word", async () => {
    // The run is six chips wide and the bar is 390px. Scrolled, it read as
    // broken chrome; this is one press, and the only way to the list at all on
    // a screen with no `?` key to hit.
    screenIs(390);
    serve({ review: review() });
    render(<App />);
    await waitForReading("a.rs");

    fireEvent.click(screen.getByRole("button", { name: /keys/i }));

    const dialog = await screen.findByRole("dialog");

    expect(dialog.textContent).toContain("Keys");
  });
});

describe("the room under the last file", () => {
  it("is scrollable content, so a short pane cannot grow past the row it was given", async () => {
    // It was the pane's own bottom padding. A pane shorter than the padding —
    // a narrow screen with the sidebar open — grew past its grid row and drew
    // over the key bar, and the page picked up a scrollbar of its own.
    serve({ review: review() });
    render(<App />);
    await waitForReading("a.rs");

    const pane = document.querySelector(".pane");

    expect(pane?.lastElementChild?.classList.contains("tail")).toBe(true);
  });
});
