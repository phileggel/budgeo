import { act, fireEvent, render, screen } from "@testing-library/react";
import { KEY_TIP_DELAY, KeyTip } from "./KeyTip";
import { dropPlace, droppedPosition } from "./useDragReorder";

describe("the mouse, as the common frontend spec says (#70)", () => {
  it("UXC-520: a control shows its action and key once the pointer rests on it", () => {
    vi.useFakeTimers();
    try {
      render(
        <KeyTip label="Nouveau compte" keys={["Ctrl", "N"]}>
          <button type="button">Nouveau compte</button>
        </KeyTip>,
      );
      const button = screen.getByRole("button", { name: "Nouveau compte" });
      fireEvent.mouseEnter(button.parentElement as HTMLElement);
      expect(screen.queryByRole("tooltip")).not.toBeInTheDocument();
      act(() => {
        vi.advanceTimersByTime(KEY_TIP_DELAY);
      });
      expect(screen.getByRole("tooltip")).toHaveTextContent("Nouveau compteCtrlN");
      fireEvent.mouseLeave(button.parentElement as HTMLElement);
      expect(screen.queryByRole("tooltip")).not.toBeInTheDocument();
    } finally {
      vi.useRealTimers();
    }
  });

  it("UXC-460: a drop falls just after the row shown above it, or first; far off, outside", () => {
    const rows = [
      { id: "a", top: 100, bottom: 130, left: 0, right: 600 },
      { id: "b", top: 130, bottom: 160, left: 0, right: 600 },
    ];
    expect(dropPlace(rows, 10, 105)).toEqual({ above: null, inside: true });
    expect(dropPlace(rows, 10, 150)).toEqual({ above: "b", inside: true });
    expect(dropPlace(rows, 10, 140)).toEqual({ above: "a", inside: true });
    // UXC-470: far below the group, or beside the list at its rows' height, is outside.
    expect(dropPlace(rows, 10, 400).inside).toBe(false);
    expect(dropPlace(rows, 900, 140).inside).toBe(false);
  });

  it("UXC-460: the position taken after a drop, or none when it stays in place", () => {
    expect(droppedPosition(3, null)).toBe(1);
    expect(droppedPosition(3, { position: 1 })).toBe(2);
    expect(droppedPosition(1, { position: 3 })).toBe(3);
    expect(droppedPosition(2, { position: 1 })).toBeNull();
  });
});
