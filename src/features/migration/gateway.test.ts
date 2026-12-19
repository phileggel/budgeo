import { commands } from "../../commands";
import { migrationGateway } from "./gateway";

vi.mock("../../commands", () => ({ commands: { previewMigration: vi.fn() } }));

const command = vi.mocked(commands.previewMigration);

describe("the migration's gateway (FE-8)", () => {
  it("gives the backend's typed error as it is", async () => {
    command.mockRejectedValue({ code: "not_empty" });
    expect(await migrationGateway.previewMigration("fr", () => {})).toEqual({
      status: "error",
      error: { code: "not_empty" },
    });
  });

  it("gives a failure that is not a typed error as storage_failure", async () => {
    command.mockRejectedValue("invalid args");
    expect(await migrationGateway.previewMigration("fr", () => {})).toEqual({
      status: "error",
      error: { code: "storage_failure" },
    });
  });
});
