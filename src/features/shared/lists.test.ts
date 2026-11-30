import { byName, nextSelection } from "./lists";

describe("lists", () => {
  it("UXC-100: an item that leaves the list passes the selection on", () => {
    expect(nextSelection(["a", "b", "c"], ["a", "c"], "b")).toBe("c");
    expect(nextSelection(["a", "b", "c"], ["a", "b"], "c")).toBe("b");
    expect(nextSelection(["a"], [], "a")).toBeNull();
    expect(nextSelection([], ["a", "b"], null)).toBe("a");
  });

  it("UXC-140: named items are in the alphabetical order of the language", () => {
    const names = byName([{ name: "Écureuil" }, { name: "banque" }, { name: "Zèbre" }], "fr");
    expect(names.map((item) => item.name)).toEqual(["banque", "Écureuil", "Zèbre"]);
  });
});
