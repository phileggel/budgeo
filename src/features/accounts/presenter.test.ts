import { readAmount } from "./presenter";

describe("accounts presenter", () => {
  it("UXC-310, UXC-320: an amount is read in whole cents, a fraction of a cent refused", () => {
    expect(readAmount("1 250,40")).toEqual({ cents: 125040 });
    expect(readAmount("1250.4")).toEqual({ cents: 125040 });
    expect(readAmount("−12")).toEqual({ cents: -1200 });
    expect(readAmount("12,345")).toEqual({ problem: "fraction" });
    expect(readAmount("12,3,4")).toEqual({ problem: "unreadable" });
    expect(readAmount("")).toEqual({ problem: "unreadable" });
  });
});
