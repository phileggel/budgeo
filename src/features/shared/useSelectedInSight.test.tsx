import { render } from "@testing-library/react";
import { useRef } from "react";
import { layOut } from "../../test-support";
import { useSelectedInSight } from "./useSelectedInSight";

/** A list of items in the given order, the one named `selected` selected. */
function List({ order, selected }: { order: string[]; selected: string | null }) {
  const list = useRef<HTMLDivElement>(null);
  useSelectedInSight(
    list,
    selected === null ? null : `item-${selected}`,
    order.indexOf(selected ?? ""),
  );
  return (
    <div ref={list} role="listbox" data-testid="list">
      {order.map((name) => (
        <div
          key={name}
          id={`item-${name}`}
          role="option"
          tabIndex={-1}
          aria-selected={name === selected}
        />
      ))}
    </div>
  );
}

describe("useSelectedInSight", () => {
  it("UXC-085: the list follows the selected item when it moves, and stays when it is in sight", () => {
    const { getByTestId, rerender } = render(<List order={["a", "b", "c"]} selected="a" />);
    const list = getByTestId("list");
    layOut(list, 40, 80);
    // Moved to the second place: still whole in sight.
    rerender(<List order={["b", "a", "c"]} selected="a" />);
    expect(list.scrollTop).toBe(0);
    // Moved to the third place: out of sight, the list scrolls by one item.
    rerender(<List order={["b", "c", "a"]} selected="a" />);
    expect(list.scrollTop).toBe(40);
    // Moved back to the first place: the list scrolls back.
    rerender(<List order={["a", "b", "c"]} selected="a" />);
    expect(list.scrollTop).toBe(0);
    // With no item selected, the list stays.
    rerender(<List order={["a", "b", "c"]} selected={null} />);
    expect(list.scrollTop).toBe(0);
  });
});
