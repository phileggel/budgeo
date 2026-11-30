import { fireEvent, screen } from "@testing-library/react";
import { App } from "./App";
import { shellGateway } from "./features/shell/gateway";
import { renderWithCache } from "./test-support";

vi.mock("./features/shell/gateway", () => ({
  shellGateway: {
    appInfo: vi.fn(),
    checkForNewerVersion: vi.fn().mockResolvedValue(null),
    receiveNewerVersion: vi.fn(),
    installNewerVersion: vi.fn(),
  },
}));
vi.mock("./features/accounts/AccountsView", () => ({
  AccountsView: ({ onOpen, cameFrom }: { onOpen: (id: string) => void; cameFrom?: string }) => (
    <>
      <p>accounts view{cameFrom && `, back from ${cameFrom}`}</p>
      <button type="button" onClick={() => onOpen("a1")}>
        open a1
      </button>
    </>
  ),
}));
vi.mock("./features/transactions/TransactionsView", () => ({
  TransactionsView: ({ accountId, onBack }: { accountId: string; onBack: () => void }) => (
    <>
      <p>transactions view of {accountId}</p>
      <button type="button" onClick={onBack}>
        back
      </button>
    </>
  ),
}));
vi.mock("./features/categories/CategoriesView", () => ({
  CategoriesView: () => <p>categories view</p>,
}));
vi.mock("./features/payees/PayeesView", () => ({ PayeesView: () => <p>payees view</p> }));

describe("App (#37: the window reads through the shell's gateway)", () => {
  it("shows the application's name and version in French", async () => {
    vi.mocked(shellGateway.appInfo).mockResolvedValue({ name: "Budgeo", version: "0.1.0" });
    renderWithCache(<App />);
    expect(screen.getByText("Budgeo")).toBeInTheDocument();
    expect(await screen.findByText("Version 0.1.0")).toBeInTheDocument();
    expect(shellGateway.appInfo).toHaveBeenCalledTimes(1);
  });

  it("opens on the view accounts, named in the navigation (ACV-010)", async () => {
    vi.mocked(shellGateway.appInfo).mockResolvedValue({ name: "Budgeo", version: "0.1.0" });
    renderWithCache(<App />);
    expect(screen.getByRole("navigation")).toHaveTextContent("ComptesCatégoriesTiers");
    expect(screen.getByText("accounts view")).toBeInTheDocument();
  });

  it("says when the version cannot be read", async () => {
    vi.mocked(shellGateway.appInfo).mockRejectedValue(new Error("no core"));
    renderWithCache(<App />);
    expect(await screen.findByRole("alert")).toHaveTextContent(
      "La version de l'application est introuvable.",
    );
  });

  it("keeps the view accounts usable while a newer version downloads (#49, SHV-160)", async () => {
    vi.mocked(shellGateway.appInfo).mockResolvedValue({ name: "Budgeo", version: "0.1.0" });
    vi.mocked(shellGateway.checkForNewerVersion).mockResolvedValue({ version: "0.3.0" });
    vi.mocked(shellGateway.receiveNewerVersion).mockReturnValue(new Promise(() => {}));
    renderWithCache(<App />);
    fireEvent.click(await screen.findByRole("button", { name: "Installer" }));
    expect(await screen.findByRole("progressbar")).toBeInTheDocument();
    expect(screen.getByText("accounts view")).toBeInTheDocument();
    expect(screen.queryByRole("dialog")).not.toBeInTheDocument();
  });

  it("SHV-200: Ctrl+2, or a click on Categories, shows the view categories; Ctrl+1 goes back", async () => {
    vi.mocked(shellGateway.appInfo).mockResolvedValue({ name: "Budgeo", version: "0.1.0" });
    renderWithCache(<App />);
    fireEvent.keyDown(window, { key: "é", code: "Digit2", ctrlKey: true });
    expect(screen.getByText("categories view")).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Catégories" })).toHaveAttribute(
      "aria-current",
      "page",
    );
    fireEvent.keyDown(window, { key: "&", code: "Digit1", ctrlKey: true });
    expect(screen.getByText("accounts view")).toBeInTheDocument();
    fireEvent.click(screen.getByRole("button", { name: "Catégories" }));
    expect(screen.getByText("categories view")).toBeInTheDocument();
  });

  it("SHV-200: Ctrl+3, or a click on Payees, shows the view payees, third in the navigation", async () => {
    vi.mocked(shellGateway.appInfo).mockResolvedValue({ name: "Budgeo", version: "0.1.0" });
    renderWithCache(<App />);
    fireEvent.keyDown(window, { key: '"', code: "Digit3", ctrlKey: true });
    expect(screen.getByText("payees view")).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Tiers" })).toHaveAttribute("aria-current", "page");
    fireEvent.click(screen.getByRole("button", { name: "Comptes" }));
    expect(screen.getByText("accounts view")).toBeInTheDocument();
    fireEvent.click(screen.getByRole("button", { name: "Tiers" }));
    expect(screen.getByText("payees view")).toBeInTheDocument();
  });

  it("SHV-200: while a name is typed in place, Ctrl+2 does nothing", async () => {
    vi.mocked(shellGateway.appInfo).mockResolvedValue({ name: "Budgeo", version: "0.1.0" });
    renderWithCache(
      <>
        <App />
        <input aria-label="Nom" />
      </>,
    );
    const field = screen.getByRole("textbox", { name: "Nom" });
    fireEvent.keyDown(field, { key: "é", code: "Digit2", ctrlKey: true });
    expect(screen.getByText("accounts view")).toBeInTheDocument();
  });

  it("ACV-500, SHV-200: an account opened shows its transactions, Accounts marked in the navigation", async () => {
    vi.mocked(shellGateway.appInfo).mockResolvedValue({ name: "Budgeo", version: "0.1.0" });
    renderWithCache(<App />);
    fireEvent.click(screen.getByRole("button", { name: "open a1" }));
    expect(screen.getByText("transactions view of a1")).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Comptes" })).toHaveAttribute("aria-current", "page");
  });

  it("ACV-510: back from the transactions, the view accounts selects the account opened", async () => {
    vi.mocked(shellGateway.appInfo).mockResolvedValue({ name: "Budgeo", version: "0.1.0" });
    renderWithCache(<App />);
    fireEvent.click(screen.getByRole("button", { name: "open a1" }));
    fireEvent.click(screen.getByRole("button", { name: "back" }));
    expect(screen.getByText("accounts view, back from a1")).toBeInTheDocument();
    // SHV-200: Ctrl+1 on the view accounts changes nothing.
    fireEvent.keyDown(window, { key: "&", code: "Digit1", ctrlKey: true });
    expect(screen.getByText("accounts view, back from a1")).toBeInTheDocument();
  });

  it("TRV-030: Ctrl+1, or a click on Accounts, shows the view accounts as it opens", async () => {
    vi.mocked(shellGateway.appInfo).mockResolvedValue({ name: "Budgeo", version: "0.1.0" });
    renderWithCache(<App />);
    fireEvent.click(screen.getByRole("button", { name: "open a1" }));
    fireEvent.keyDown(window, { key: "&", code: "Digit1", ctrlKey: true });
    expect(screen.getByText("accounts view")).toBeInTheDocument();
    fireEvent.click(screen.getByRole("button", { name: "open a1" }));
    fireEvent.click(screen.getByRole("button", { name: "Comptes" }));
    expect(screen.getByText("accounts view")).toBeInTheDocument();
  });
});
