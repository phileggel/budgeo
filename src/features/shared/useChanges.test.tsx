import { QueryClientProvider } from "@tanstack/react-query";
import { act, render } from "@testing-library/react";
import type { Changes } from "../../bindings";
import { sharedGateway } from "./gateway";
import { makeQueryClient, queryKeys } from "./queries";
import { useChanges } from "./useChanges";

vi.mock("./gateway", () => ({ sharedGateway: { onChanges: vi.fn() } }));

function Listener() {
  useChanges();
  return null;
}

describe("useChanges (ADR-002, #57)", () => {
  it("marks stale what the facts touch, everything but the first start when changes were lost, and stops on unmount", async () => {
    let deliver: (changes: Changes) => void = () => {};
    const unlisten = vi.fn();
    vi.mocked(sharedGateway.onChanges).mockImplementation(async (handler) => {
      deliver = handler;
      return unlisten;
    });
    const client = makeQueryClient();
    client.setQueryData(queryKeys.accounts.overview, "overview");
    client.setQueryData(queryKeys.firstStart, null);
    const { unmount } = render(
      <QueryClientProvider client={client}>
        <Listener />
      </QueryClientProvider>,
    );
    await act(async () => {});
    const stale = (key: readonly string[]) => client.getQueryState(key)?.isInvalidated;
    act(() =>
      deliver({
        changes: [{ domain: "accounts", account_id: null, facts: ["bank_created"] }],
        everything: false,
      }),
    );
    expect(stale(queryKeys.accounts.overview)).toBe(true);
    expect(stale(queryKeys.firstStart)).toBe(false);
    act(() => deliver({ changes: [], everything: true }));
    expect(stale(queryKeys.firstStart)).toBe(false);
    unmount();
    expect(unlisten).toHaveBeenCalled();
  });
});
