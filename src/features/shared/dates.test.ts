import { dateFormatter } from "./dates";

describe("dates", () => {
  it("TRV-010, IMV-200: a date shows in the interface's language", () => {
    expect(dateFormatter("fr")("2026-11-02")).toBe("02/11/2026");
    expect(dateFormatter("en-GB")("2026-11-28")).toBe("28/11/2026");
  });
});
