import { holds, kindAndPath, readAmount } from "./text";

describe("a category's label", () => {
  it("PYV-270: is its kind's label, then its path", () => {
    expect(kindAndPath("Dépenses", ["Alimentation", "Courses"])).toBe(
      "Dépenses › Alimentation › Courses",
    );
  });
});

describe("what the owner types", () => {
  it("PYV-180: the name holds the text anywhere, capitals and accents aside", () => {
    expect(holds("Électricité du Sud", "electricite")).toBe(true);
    expect(holds("Électricité du Sud", "DU S")).toBe(true);
    expect(holds("Garage du Pont", "écé")).toBe(false);
    expect(holds("Garage du Pont", "")).toBe(true);
  });

  it("UXC-310, UXC-320, ACC-015: an amount is read with two decimals at most, in the core's units", () => {
    expect(readAmount("1 250,40")).toEqual({ amount: 125_040_000 });
    expect(readAmount("1250.4")).toEqual({ amount: 125_040_000 });
    expect(readAmount("−12")).toEqual({ amount: -1_200_000 });
    expect(readAmount("12,345")).toEqual({ problem: "fraction" });
    expect(readAmount("12,3,4")).toEqual({ problem: "unreadable" });
    expect(readAmount("")).toEqual({ problem: "unreadable" });
  });
});
