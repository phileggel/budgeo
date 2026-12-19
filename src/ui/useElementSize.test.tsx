import { act, render, screen } from "@testing-library/react";
import { useRef } from "react";
import { useElementSize } from "./useElementSize";

function Sized() {
  const box = useRef<HTMLDivElement>(null);
  const { width, height } = useElementSize(box);
  return <div ref={box}>{`${width}×${height}`}</div>;
}

describe("useElementSize (#111)", () => {
  it("measures the element, then again each time it is resized, and stops on unmount", () => {
    let resized: () => void = () => {};
    const disconnect = vi.fn();
    vi.stubGlobal(
      "ResizeObserver",
      class {
        constructor(callback: () => void) {
          resized = callback;
        }
        observe() {}
        disconnect = disconnect;
      },
    );
    let size = { width: 760, height: 420 };
    const width = vi.spyOn(HTMLElement.prototype, "clientWidth", "get");
    const height = vi.spyOn(HTMLElement.prototype, "clientHeight", "get");
    width.mockImplementation(() => size.width);
    height.mockImplementation(() => size.height);
    try {
      const { unmount } = render(<Sized />);
      expect(screen.getByText("760×420")).toBeInTheDocument();
      size = { width: 1_100, height: 500 };
      act(() => resized());
      expect(screen.getByText("1100×500")).toBeInTheDocument();
      unmount();
      expect(disconnect).toHaveBeenCalled();
    } finally {
      width.mockRestore();
      height.mockRestore();
      vi.unstubAllGlobals();
    }
  });

  it("gives 0 by 0 where nothing is laid out", () => {
    render(<Sized />);
    expect(screen.getByText("0×0")).toBeInTheDocument();
  });
});
