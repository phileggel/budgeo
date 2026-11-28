import { render, screen } from "@testing-library/react";
import { App } from "./App";
import { commands } from "./commands";

vi.mock("./commands", () => ({ commands: { appInfo: vi.fn() } }));

describe("App", () => {
  it("shows the application's name and version in French", async () => {
    vi.mocked(commands.appInfo).mockResolvedValue({ name: "Budgeo", version: "0.1.0" });
    render(<App />);
    expect(screen.getByRole("heading", { name: "Budgeo" })).toBeInTheDocument();
    expect(await screen.findByText("Version 0.1.0")).toBeInTheDocument();
  });

  it("says when the version cannot be read", async () => {
    vi.mocked(commands.appInfo).mockRejectedValue(new Error("no core"));
    render(<App />);
    expect(await screen.findByRole("alert")).toHaveTextContent(
      "La version de l'application est introuvable.",
    );
  });
});
