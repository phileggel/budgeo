import { render, screen } from "@testing-library/react";
import { App } from "./App";
import { shellGateway } from "./features/shell/gateway";

vi.mock("./features/shell/gateway", () => ({ shellGateway: { appInfo: vi.fn() } }));
vi.mock("./features/accounts/AccountsView", () => ({ AccountsView: () => <p>accounts view</p> }));

describe("App (#37: the window reads through the shell's gateway)", () => {
  it("shows the application's name and version in French", async () => {
    vi.mocked(shellGateway.appInfo).mockResolvedValue({ name: "Budgeo", version: "0.1.0" });
    render(<App />);
    expect(screen.getByText("Budgeo")).toBeInTheDocument();
    expect(await screen.findByText("Version 0.1.0")).toBeInTheDocument();
    expect(shellGateway.appInfo).toHaveBeenCalledTimes(1);
  });

  it("opens on the view accounts, named in the navigation (ACV-010)", async () => {
    vi.mocked(shellGateway.appInfo).mockResolvedValue({ name: "Budgeo", version: "0.1.0" });
    render(<App />);
    expect(screen.getByRole("navigation")).toHaveTextContent("Comptes");
    expect(screen.getByText("accounts view")).toBeInTheDocument();
  });

  it("says when the version cannot be read", async () => {
    vi.mocked(shellGateway.appInfo).mockRejectedValue(new Error("no core"));
    render(<App />);
    expect(await screen.findByRole("alert")).toHaveTextContent(
      "La version de l'application est introuvable.",
    );
  });
});
