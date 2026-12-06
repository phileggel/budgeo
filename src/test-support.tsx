import { QueryClientProvider } from "@tanstack/react-query";
import { render } from "@testing-library/react";
import type { ReactElement } from "react";
import { onTestFinished, vi } from "vitest";
import { makeQueryClient } from "./features/shared/queries";

/** Renders `ui` under a cache of its own, as the window has (tests only). */
export function renderWithCache(ui: ReactElement) {
  return render(<QueryClientProvider client={makeQueryClient()}>{ui}</QueryClientProvider>);
}

/**
 * Gives a list a layout, which the test environment has not (tests only): its items, those
 * that can be selected, are `item` pixels high, one under the other, in a list `view` pixels
 * high that shows them from its `scrollTop`. The layout ends with its test.
 */
export function layOut(list: HTMLElement, item: number, view: number): void {
  const at = (top: number, bottom: number) => ({ top, bottom }) as DOMRect;
  const layout = vi
    .spyOn(HTMLElement.prototype, "getBoundingClientRect")
    .mockImplementation(function (this: HTMLElement) {
      if (this === list) return at(0, view);
      const items = [...list.querySelectorAll("[aria-selected]")];
      const top = items.indexOf(this) * item - list.scrollTop;
      return at(top, top + item);
    });
  onTestFinished(() => layout.mockRestore());
}
