import { listen } from "@tauri-apps/api/event";
import type { Changes } from "../../bindings";
import { accountsGateway } from "./gateway";

vi.mock("@tauri-apps/api/event", () => ({ listen: vi.fn() }));

/** Hands the gateway's handler one event of the core's changes (ADR-002). */
async function deliver(payload: Changes): Promise<boolean> {
  let handler: ((event: { payload: Changes }) => void) | undefined;
  vi.mocked(listen).mockImplementation(async (_event, h) => {
    handler = h as typeof handler;
    return () => {};
  });
  const onChange = vi.fn();
  await accountsGateway.onAccountsChanged(onChange);
  handler?.({ payload });
  return onChange.mock.calls.length > 0;
}

describe("accounts gateway: the core's changes (#57, ADR-002)", () => {
  it("calls back when a change touches the accounts", async () => {
    expect(
      await deliver({
        changes: [{ domain: "accounts", facts: ["account_created"] }],
        everything: false,
      }),
    ).toBe(true);
  });

  it("calls back when changes were lost, so the view reads everything again", async () => {
    expect(await deliver({ changes: [], everything: true })).toBe(true);
  });

  it("does not call back when no change touches the accounts", async () => {
    expect(await deliver({ changes: [], everything: false })).toBe(false);
  });
});
