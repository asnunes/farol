import {
  render as mount,
  renderHook as mountHook,
} from "@testing-library/react";
import type { ReactElement } from "react";
import { ReviewQueries } from "@/ReviewQueries";

export * from "@testing-library/react";

export function render(ui: ReactElement) {
  return mount(ui, { wrapper: ReviewQueries });
}

export function renderHook<T>(hook: () => T) {
  return mountHook(hook, { wrapper: ReviewQueries });
}
