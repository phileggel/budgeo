import { byName, nextSelection, scrollToShow } from "./lists";

describe("lists", () => {
  it("UXC-100: an item that leaves the list passes the selection on", () => {
    expect(nextSelection(["a", "b", "c"], ["a", "c"], "b")).toBe("c");
    expect(nextSelection(["a", "b", "c"], ["a", "b"], "c")).toBe("b");
    expect(nextSelection(["a"], [], "a")).toBeNull();
    expect(nextSelection([], ["a", "b"], null)).toBe("a");
  });

  it("UXC-085: a list scrolls just enough to show an item whole, and not when it is in sight", () => {
    // A list 100 pixels high, scrolled by 200; an item 40 pixels high.
    expect(scrollToShow(200, { top: 0, bottom: 100 }, { top: 80, bottom: 120 })).toBe(220);
    expect(scrollToShow(200, { top: 0, bottom: 100 }, { top: -30, bottom: 10 })).toBe(170);
    expect(scrollToShow(200, { top: 0, bottom: 100 }, { top: 60, bottom: 100 })).toBe(200);
    expect(scrollToShow(200, { top: 0, bottom: 100 }, { top: 0, bottom: 40 })).toBe(200);
  });

  it("UXC-140: named items are in the alphabetical order of the language", () => {
    const names = byName([{ name: "Écureuil" }, { name: "banque" }, { name: "Zèbre" }], "fr");
    expect(names.map((item) => item.name)).toEqual(["banque", "Écureuil", "Zèbre"]);
  });
});
