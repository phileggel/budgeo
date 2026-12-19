import { fireEvent, screen, waitFor, within } from "@testing-library/react";
import { App } from "./App";
import { shellGateway } from "./shell/gateway";
import { renderWithCache } from "./test-support";
import { SHELL_KEYS_ACT } from "./ui/shortcuts";

vi.mock("./shell/gateway", () => ({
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
  TransactionsView: ({
    accountId,
    onBack,
    onValue,
  }: {
    accountId: string;
    onBack: () => void;
    onValue: (account: object) => void;
  }) => (
    <>
      <p>transactions view of {accountId}</p>
      <button type="button" onClick={onBack}>
        back
      </button>
      <button
        type="button"
        onClick={() => onValue({ account_id: accountId, name: "PEA", bank_balance: 0 })}
      >
        value
      </button>
    </>
  ),
}));
vi.mock("./features/categories/CategoriesView", () => ({
  CategoriesView: () => <p>categories view</p>,
}));
vi.mock("./features/migration/gateway", () => ({
  migrationGateway: {
    chooseMigrationFolder: vi.fn(),
    migrateFormerSoftware: vi.fn(),
  },
}));
vi.mock("./features/payees/PayeesView", () => ({
  PayeesView: () => (
    <>
      <p>payees view</p>
      {/* PYV-290: the search field lets the shell's keys act. */}
      <input aria-label="search" {...SHELL_KEYS_ACT} />
    </>
  ),
}));

beforeEach(() => {
  localStorage.clear();
  // A test that finds a newer version holds the navigation open (SHV-270); the others find none.
  vi.mocked(shellGateway.checkForNewerVersion).mockResolvedValue(null);
  vi.mocked(shellGateway.appInfo).mockResolvedValue({ name: "Budgeo", version: "0.1.0" });
});

const ctrlB = () => fireEvent.keyDown(window, { key: "b", code: "KeyB", ctrlKey: true });
const navigationOpen = () => screen.queryByRole("navigation") !== null;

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

  it("SHV-010, SHV-250: the navigation is open at the first start", () => {
    renderWithCache(<App />);
    expect(navigationOpen()).toBe(true);
    expect(screen.getByRole("button", { name: "Fermer la navigation" })).toBeInTheDocument();
  });

  it("SHV-230, SHV-240: Ctrl+B, or « and », close and open the navigation", () => {
    renderWithCache(<App />);
    ctrlB();
    expect(navigationOpen()).toBe(false);
    expect(screen.queryByRole("button", { name: "Importer…" })).not.toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "Raccourcis clavier" })).not.toBeInTheDocument();
    ctrlB();
    expect(navigationOpen()).toBe(true);
    fireEvent.click(screen.getByRole("button", { name: "Fermer la navigation" }));
    expect(navigationOpen()).toBe(false);
    fireEvent.click(screen.getByRole("button", { name: "Ouvrir la navigation" }));
    expect(navigationOpen()).toBe(true);
  });

  it("SHV-250: Budgeo starts with the navigation as the owner last set it", () => {
    const first = renderWithCache(<App />);
    ctrlB();
    first.unmount();
    renderWithCache(<App />);
    expect(navigationOpen()).toBe(false);
    expect(screen.getByRole("button", { name: "Ouvrir la navigation" })).toBeInTheDocument();
  });

  it("SHV-260: a closed navigation keeps its keys", async () => {
    renderWithCache(<App />);
    ctrlB();
    fireEvent.keyDown(window, { key: "é", code: "Digit2", ctrlKey: true });
    expect(screen.getByText("categories view")).toBeInTheDocument();
    fireEvent.keyDown(window, { key: "F1" });
    expect(await screen.findByRole("dialog", { name: "Raccourcis clavier" })).toBeInTheDocument();
    fireEvent.keyDown(window, { key: "F1" });
    fireEvent.keyDown(window, { key: '"', code: "Digit3", ctrlKey: true });
    expect(screen.getByText("payees view")).toBeInTheDocument();
    fireEvent.keyDown(window, { key: "&", code: "Digit1", ctrlKey: true });
    expect(screen.getByText("accounts view")).toBeInTheDocument();
    fireEvent.keyDown(window, { key: "i", ctrlKey: true });
    expect(
      await screen.findByRole("dialog", { name: "Importer depuis MS Comptes Bancaires" }),
    ).toBeInTheDocument();
  });

  it("SHV-230: Ctrl+B held down toggles once", () => {
    renderWithCache(<App />);
    ctrlB();
    fireEvent.keyDown(window, { key: "b", code: "KeyB", ctrlKey: true, repeat: true });
    expect(navigationOpen()).toBe(false);
  });

  it("SHV-280: while a dialog is open, Ctrl+B does nothing", async () => {
    renderWithCache(<App />);
    fireEvent.keyDown(window, { key: "F1" });
    await screen.findByRole("dialog");
    ctrlB();
    expect(navigationOpen()).toBe(true);
  });

  it("PYV-290, TRV-230: Ctrl+B keeps its meaning in a search field", () => {
    renderWithCache(<App />);
    fireEvent.keyDown(window, { key: '"', code: "Digit3", ctrlKey: true });
    fireEvent.keyDown(screen.getByRole("textbox", { name: "search" }), {
      key: "b",
      code: "KeyB",
      ctrlKey: true,
    });
    expect(navigationOpen()).toBe(false);
  });

  it("SHV-270: an update state opens a closed navigation, and Ctrl+B leaves it open", async () => {
    localStorage.setItem("budgeo.navigation", "closed");
    vi.mocked(shellGateway.checkForNewerVersion).mockResolvedValue({ version: "0.3.0" });
    renderWithCache(<App />);
    expect(await screen.findByRole("button", { name: "Installer" })).toBeInTheDocument();
    // The update state reaches the shell once the foot has drawn it.
    await waitFor(() => expect(navigationOpen()).toBe(true));
    ctrlB();
    expect(navigationOpen()).toBe(true);
    const close = screen.getByRole("button", { name: "Fermer la navigation" });
    expect(close).toBeDisabled();
    fireEvent.click(close);
    expect(navigationOpen()).toBe(true);
  });

  it("SHV-290: the keyboard help lists Ctrl+B with what it does there", async () => {
    renderWithCache(<App />);
    fireEvent.keyDown(window, { key: "F1" });
    const help = await screen.findByRole("dialog", { name: "Raccourcis clavier" });
    expect(within(help).getByText("Fermer la navigation")).toBeInTheDocument();
    fireEvent.keyDown(window, { key: "F1" });
    ctrlB();
    fireEvent.keyDown(window, { key: "F1" });
    const again = await screen.findByRole("dialog", { name: "Raccourcis clavier" });
    expect(within(again).getByText("Ouvrir la navigation")).toBeInTheDocument();
  });

  it("TRV-330: an investment's value opens over its transactions", async () => {
    renderWithCache(<App />);
    fireEvent.click(screen.getByRole("button", { name: "open a1" }));
    const value = screen.getByRole("button", { name: "value" });
    value.focus();
    fireEvent.click(value);
    const dialog = await screen.findByRole("dialog", { name: "Valeur de « PEA »" });
    expect(screen.getByText("transactions view of a1")).toBeInTheDocument();
    fireEvent.keyDown(dialog, { key: "Escape" });
    expect(screen.queryByRole("dialog")).not.toBeInTheDocument();
    expect(value).toHaveFocus();
  });
});
