import { afterEach, expect, it, vi } from "vitest";
import { scrollToFile, scrollToLens } from "./scroll";

afterEach(() => {
  window.dispatchEvent(new Event("wheel"));
  document.body.innerHTML = "";
  vi.unstubAllGlobals();
  vi.restoreAllMocks();
});

it("keeps the selected file in place when an earlier lazy diff expands, until reader input", () => {
  let changed: ResizeObserverCallback = () => {};
  const disconnect = vi.fn();

  vi.stubGlobal(
    "ResizeObserver",
    class {
      constructor(callback: ResizeObserverCallback) {
        changed = callback;
      }
      observe() {}
      disconnect = disconnect;
    },
  );
  vi.stubGlobal("requestAnimationFrame", (callback: FrameRequestCallback) => {
    callback(0);

    return 1;
  });
  vi.stubGlobal("CSS", { escape: (value: string) => value });
  document.body.innerHTML =
    '<main class="pane"><section></section><section class="filesection" data-path="last.rs"></section></main>';
  const pane = document.querySelector<HTMLElement>("main")!;
  const target = document.querySelector<HTMLElement>("[data-path]")!;

  target.scrollIntoView = vi.fn();
  let top = 50;

  vi.spyOn(target, "getBoundingClientRect").mockImplementation(
    () => ({ top }) as DOMRect,
  );
  scrollToFile("last.rs");
  top = 550;
  changed([], {} as ResizeObserver);
  expect(pane.scrollTop).toBe(500);
  window.dispatchEvent(new Event("wheel"));
  expect(disconnect).toHaveBeenCalled();
});

it("enters the first block lens through its heading after the PR lenses", () => {
  immediateFrames();
  document.body.innerHTML = `
    <main class="pane">
      <section data-lens-key="pr:risk"></section>
      <section class="report-block" data-block="core">
        <h2>The behavior</h2><p>Why it changes.</p><div>Discussion</div>
        <section class="report-lens" data-lens-key="block:core:summary"></section>
        <section class="report-lens" data-lens-key="block:core:architecture"></section>
      </section>
    </main>`;
  const block = document.querySelector<HTMLElement>(".report-block")!;

  const lens = document.querySelector<HTMLElement>(
    '[data-lens-key="block:core:summary"]',
  )!;

  block.scrollIntoView = vi.fn();
  lens.scrollIntoView = vi.fn();

  scrollToLens("block:core:summary");

  expect(block.scrollIntoView).toHaveBeenCalledWith({ block: "start" });
  expect(lens.scrollIntoView).not.toHaveBeenCalled();
});

it("keeps a later block lens as its own destination", () => {
  immediateFrames();
  document.body.innerHTML = `
    <main class="pane"><section class="report-block" data-block="core">
      <h2>The behavior</h2>
      <section class="report-lens" data-lens-key="block:core:summary"></section>
      <section class="report-lens" data-lens-key="block:core:architecture"></section>
    </section></main>`;
  const block = document.querySelector<HTMLElement>(".report-block")!;

  const lens = document.querySelector<HTMLElement>(
    '[data-lens-key="block:core:architecture"]',
  )!;

  block.scrollIntoView = vi.fn();
  lens.scrollIntoView = vi.fn();

  scrollToLens("block:core:architecture");

  expect(lens.scrollIntoView).toHaveBeenCalledWith({ block: "start" });
  expect(block.scrollIntoView).not.toHaveBeenCalled();
});

it("opens Files and lands on the requested file rather than its report or citation", () => {
  immediateFrames();
  document.body.innerHTML = `
    <main class="pane"><section class="report-block" data-block="core">
      <h2>The behavior</h2>
      <section class="report-lens" data-lens-key="block:core:summary">
        <p>Read <button data-reference="implementation">src/core.rs</button>.</p>
      </section>
      <div class="block-files"><details class="source-group">
        <summary>Files in this block</summary>
        <div class="filesection" data-path="src/core.rs"></div>
      </details></div>
    </section></main>`;
  const block = document.querySelector<HTMLElement>(".report-block")!;
  const lens = document.querySelector<HTMLElement>(".report-lens")!;
  const file = document.querySelector<HTMLElement>(".filesection")!;
  const files = document.querySelector<HTMLDetailsElement>("details")!;

  block.scrollIntoView = vi.fn();
  lens.scrollIntoView = vi.fn();
  file.scrollIntoView = vi.fn();

  scrollToFile("src/core.rs");

  expect(files.open).toBe(true);
  expect(file.scrollIntoView).toHaveBeenCalledExactlyOnceWith({
    block: "start",
  });
  expect(block.scrollIntoView).not.toHaveBeenCalled();
  expect(lens.scrollIntoView).not.toHaveBeenCalled();
});

function immediateFrames() {
  vi.stubGlobal("requestAnimationFrame", (callback: FrameRequestCallback) => {
    callback(0);

    return 1;
  });
  vi.stubGlobal("CSS", { escape: (value: string) => value });
}
