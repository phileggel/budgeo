import { act, fireEvent, render, screen } from "@testing-library/react";
import { useState } from "react";
import type { DownloadProgress } from "../../bindings";
import { Dialog } from "../../ui/Dialog";
import { shellGateway } from "./gateway";
import { NewerVersion } from "./NewerVersion";

vi.mock("./gateway", () => ({
  shellGateway: {
    appInfo: vi.fn(),
    checkForNewerVersion: vi.fn(),
    receiveNewerVersion: vi.fn(),
    installNewerVersion: vi.fn(),
  },
}));

const gateway = vi.mocked(shellGateway);

/** A promise the test settles when it chooses. */
function deferred<T>() {
  let resolve!: (value: T) => void;
  let reject!: (reason: unknown) => void;
  const promise = new Promise<T>((res, rej) => {
    resolve = res;
    reject = rej;
  });
  return { promise, resolve, reject };
}

/** The receiving the gateway started, and the progress it reports. */
function receiving() {
  const done = deferred<null>();
  let report: (progress: DownloadProgress) => void = () => {};
  gateway.receiveNewerVersion.mockImplementation((onProgress) => {
    report = onProgress;
    return done.promise;
  });
  return { done, progress: (percent: number) => act(() => report({ percent })) };
}

const available = /La version 0\.3\.0 est disponible\./;

/** Closes the dialog of `WithDialog`. */
let closeDialog: () => void = () => {};

/** The foot beside a dialog holding a value not yet saved (invented data). */
function WithDialog() {
  const [open, setOpen] = useState(true);
  closeDialog = () => setOpen(false);
  return (
    <>
      <NewerVersion />
      {open && (
        <Dialog title="Nouveau compte" actions={null}>
          <input aria-label="Nom" defaultValue="Compte à moitié saisi" />
        </Dialog>
      )}
    </>
  );
}

beforeEach(() => {
  vi.resetAllMocks();
  gateway.installNewerVersion.mockResolvedValue(null);
});

describe("NewerVersion (#49, SHV)", () => {
  it("checks once when Budgeo starts (SHV-100)", async () => {
    gateway.checkForNewerVersion.mockResolvedValue(null);
    render(<NewerVersion />);
    await act(async () => {});
    expect(gateway.checkForNewerVersion).toHaveBeenCalledTimes(1);
  });

  it("shows nothing in idle when no newer version is published (SHV-010)", async () => {
    gateway.checkForNewerVersion.mockResolvedValue(null);
    const { container } = render(<NewerVersion />);
    await act(async () => {});
    expect(container).toBeEmptyDOMElement();
  });

  it("says nothing when the check cannot be made (SHV-060)", async () => {
    gateway.checkForNewerVersion.mockRejectedValue({ code: "unreachable" });
    const { container } = render(<NewerVersion />);
    await act(async () => {});
    expect(container).toBeEmptyDOMElement();
  });

  it("shows update-available with Install when a newer version is published (SHV-020, SHV-070)", async () => {
    gateway.checkForNewerVersion.mockResolvedValue({ version: "0.3.0" });
    render(<NewerVersion />);
    expect(await screen.findByText(available)).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Installer" })).toBeInTheDocument();
  });

  it("receives and installs nothing before the owner chooses Install (SHV-120)", async () => {
    gateway.checkForNewerVersion.mockResolvedValue({ version: "0.3.0" });
    render(<NewerVersion />);
    await screen.findByText(available);
    expect(gateway.receiveNewerVersion).not.toHaveBeenCalled();
    expect(gateway.installNewerVersion).not.toHaveBeenCalled();
  });

  it("shows update-downloading with its percentage once Install is chosen (SHV-030, SHV-080)", async () => {
    gateway.checkForNewerVersion.mockResolvedValue({ version: "0.3.0" });
    const download = receiving();
    render(<NewerVersion />);
    fireEvent.click(await screen.findByRole("button", { name: "Installer" }));
    download.progress(42);
    expect(screen.getByText(/Téléchargement de la version 0\.3\.0… 42 %/)).toBeInTheDocument();
    expect(screen.getByRole("progressbar")).toHaveAttribute("aria-valuenow", "42");
    expect(screen.queryByRole("button", { name: "Installer" })).not.toBeInTheDocument();
  });

  it("installs once the newer version is received and admitted (SHV-040, SHV-140)", async () => {
    gateway.checkForNewerVersion.mockResolvedValue({ version: "0.3.0" });
    const download = receiving();
    render(<NewerVersion />);
    fireEvent.click(await screen.findByRole("button", { name: "Installer" }));
    expect(gateway.installNewerVersion).not.toHaveBeenCalled();
    await act(async () => download.done.resolve(null));
    expect(gateway.installNewerVersion).toHaveBeenCalledTimes(1);
  });

  it("shows update-failed with Retry when the version is not received or not proven (SHV-050, SHV-090)", async () => {
    gateway.checkForNewerVersion.mockResolvedValue({ version: "0.3.0" });
    const download = receiving();
    render(<NewerVersion />);
    fireEvent.click(await screen.findByRole("button", { name: "Installer" }));
    await act(async () => download.done.reject({ code: "not_proven" }));
    expect(screen.getByRole("alert")).toHaveTextContent(
      "La version 0.3.0 n'a pas pu être installée.",
    );
    expect(gateway.installNewerVersion).not.toHaveBeenCalled();
    receiving();
    fireEvent.click(screen.getByRole("button", { name: "Réessayer" }));
    expect(gateway.receiveNewerVersion).toHaveBeenCalledTimes(2);
    expect(screen.getByText(/Téléchargement de la version 0\.3\.0… 0 %/)).toBeInTheDocument();
    expect(screen.queryByRole("alert")).not.toBeInTheDocument();
  });

  it("shows update-failed when the installation cannot start (SHV-050)", async () => {
    gateway.checkForNewerVersion.mockResolvedValue({ version: "0.3.0" });
    gateway.installNewerVersion.mockRejectedValue({ code: "not_installed" });
    const download = receiving();
    render(<NewerVersion />);
    fireEvent.click(await screen.findByRole("button", { name: "Installer" }));
    await act(async () => download.done.resolve(null));
    expect(screen.getByRole("alert")).toHaveTextContent(
      "La version 0.3.0 n'a pas pu être installée.",
    );
  });

  it("waits at 100% for an open dialog to close before installing (SHV-180)", async () => {
    gateway.checkForNewerVersion.mockResolvedValue({ version: "0.3.0" });
    const download = receiving();
    render(<WithDialog />);
    fireEvent.click(await screen.findByRole("button", { name: "Installer" }));
    await act(async () => download.done.resolve(null));
    expect(gateway.installNewerVersion).not.toHaveBeenCalled();
    expect(screen.getByText(/Téléchargement de la version 0\.3\.0… 100 %/)).toBeInTheDocument();
    expect(screen.getByLabelText("Nom")).toHaveValue("Compte à moitié saisi");
    await act(async () => closeDialog());
    expect(gateway.installNewerVersion).toHaveBeenCalledTimes(1);
  });

  it("shows update-available at the foot while a dialog is open (SHV-170)", async () => {
    gateway.checkForNewerVersion.mockResolvedValue({ version: "0.3.0" });
    render(<WithDialog />);
    expect(await screen.findByText(available)).toBeInTheDocument();
    expect(screen.getByRole("dialog")).toBeInTheDocument();
  });

  it("offers the version again at the next start, nothing recorded (SHV-130)", async () => {
    gateway.checkForNewerVersion.mockResolvedValue({ version: "0.3.0" });
    const first = render(<NewerVersion />);
    await screen.findByText(available);
    first.unmount();
    render(<NewerVersion />);
    expect(await screen.findByText(available)).toBeInTheDocument();
    expect(gateway.checkForNewerVersion).toHaveBeenCalledTimes(2);
    expect(gateway.receiveNewerVersion).not.toHaveBeenCalled();
  });

  it("keeps 100% when a late progress arrives after the version is received (SHV-180)", async () => {
    gateway.checkForNewerVersion.mockResolvedValue({ version: "0.3.0" });
    const download = receiving();
    render(<WithDialog />);
    fireEvent.click(await screen.findByRole("button", { name: "Installer" }));
    await act(async () => download.done.resolve(null));
    download.progress(97);
    expect(screen.getByText(/Téléchargement de la version 0\.3\.0… 100 %/)).toBeInTheDocument();
  });

  it("gives Install no key of its own: it is a plain button (SHV-190)", async () => {
    gateway.checkForNewerVersion.mockResolvedValue({ version: "0.3.0" });
    render(<NewerVersion />);
    const install = await screen.findByRole("button", { name: "Installer" });
    expect(install).not.toHaveAttribute("accesskey");
    expect(install).not.toHaveAttribute("tabindex");
    fireEvent.keyDown(document.body, { key: "u", ctrlKey: true });
    expect(gateway.receiveNewerVersion).not.toHaveBeenCalled();
  });
});
