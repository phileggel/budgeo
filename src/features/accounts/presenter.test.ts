import { byName, nextSelection, readAmount } from "./presenter";

describe("accounts presenter", () => {
  it("UXC-310, UXC-320: an amount is read in whole cents, a fraction of a cent refused", () => {
    expect(readAmount("1 250,40")).toEqual({ cents: 125040 });
    expect(readAmount("1250.4")).toEqual({ cents: 125040 });
    expect(readAmount("−12")).toEqual({ cents: -1200 });
    expect(readAmount("12,345")).toEqual({ problem: "fraction" });
    expect(readAmount("12,3,4")).toEqual({ problem: "unreadable" });
    expect(readAmount("")).toEqual({ problem: "unreadable" });
  });

  it("UXC-100: an account that leaves the list passes the selection on", () => {
    expect(nextSelection(["a", "b", "c"], ["a", "c"], "b")).toBe("c");
    expect(nextSelection(["a", "b", "c"], ["a", "b"], "c")).toBe("b");
    expect(nextSelection(["a"], [], "a")).toBeNull();
    expect(nextSelection([], ["a", "b"], null)).toBe("a");
  });

  it("UXC-140: banks and holders are in the alphabetical order of the language", () => {
    const names = byName([{ name: "Écureuil" }, { name: "banque" }, { name: "Zèbre" }], "fr");
    expect(names.map((item) => item.name)).toEqual(["banque", "Écureuil", "Zèbre"]);
  });
});
