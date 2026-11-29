import { commands } from "../../commands";
import { shellGateway } from "./gateway";

vi.mock("../../commands", () => ({
  commands: {
    appInfo: vi.fn(),
    checkForNewerVersion: vi.fn(),
    receiveNewerVersion: vi.fn(),
    installNewerVersion: vi.fn(),
  },
}));

const command = vi.mocked(commands);

describe("shellGateway (#54: a failed call rejects with a typed error)", () => {
  it("passes the backend's NewerVersionError through", async () => {
    command.receiveNewerVersion.mockRejectedValue({ code: "not_proven" });
    await expect(shellGateway.receiveNewerVersion(() => {})).rejects.toEqual({
      code: "not_proven",
    });
  });

  it("turns the boundary's string into the call's own typed error", async () => {
    command.checkForNewerVersion.mockRejectedValue("invalid args");
    await expect(shellGateway.checkForNewerVersion()).rejects.toEqual({ code: "unreachable" });
    command.receiveNewerVersion.mockRejectedValue("invalid args");
    await expect(shellGateway.receiveNewerVersion(() => {})).rejects.toEqual({
      code: "not_received",
    });
    command.installNewerVersion.mockRejectedValue("invalid args");
    await expect(shellGateway.installNewerVersion()).rejects.toEqual({ code: "not_installed" });
  });
});
