import { act, fireEvent, render, screen, within } from "@testing-library/react";
import { useState } from "react";
import { useShortcuts } from "../../ui/shortcuts";
import { KeyboardHelp } from "./KeyboardHelp";

/** A view that declares its keys, with a field typed in place (invented labels). */
function View() {
  const [text, setText] = useState("");
  useShortcuts({
    title: "Comptes",
    keys: [
      { keys: ["Ctrl", "N"], label: "Nouveau compte" },
      { keys: ["F2"], label: "Modifier…" },
    ],
    shared: [{ keys: ["↑", "↓"], label: "Choisir un compte" }],
  });
  return (
    <>
      <input aria-label="Nom" value={text} onChange={(e) => setText(e.target.value)} />
      <KeyboardHelp />
    </>
  );
}

describe("keyboard help (KSV, SHV-210, UXC-530)", () => {
  it("KSV-010, KSV-030: F1 lists the keys of the view shown, then the shell's", async () => {
    render(<View />);
    await act(async () => {});
    fireEvent.keyDown(window, { key: "F1" });
    const dialog = screen.getByRole("dialog", { name: "Raccourcis clavier" });
    const here = within(dialog).getByRole("heading", { name: "Comptes" }).parentElement;
    expect(here).toHaveTextContent("Nouveau compteCtrlN");
    expect(here).toHaveTextContent("Modifier…F2");
    expect(
      within(dialog).getByRole("heading", { name: "Communes à toutes les vues" }).parentElement,
    ).toHaveTextContent("Choisir un compte↑↓");
    // Drawn last in the page, over any dialog already open.
    expect(document.body.lastElementChild).toContainElement(dialog);
    expect(
      within(dialog).getByRole("heading", { name: "Partout" }).parentElement,
    ).toHaveTextContent("Raccourcis clavierF1");
  });

  it("KSV-020: Escape, F1 or 'Done' closes it, the focus back where it was", async () => {
    render(<View />);
    const field = screen.getByRole("textbox", { name: "Nom" });
    field.focus();
    fireEvent.keyDown(field, { key: "F1" });
    fireEvent.keyDown(screen.getByRole("dialog"), { key: "Escape" });
    expect(screen.queryByRole("dialog")).not.toBeInTheDocument();
    expect(field).toHaveFocus();
    fireEvent.keyDown(window, { key: "F1" });
    fireEvent.keyDown(window, { key: "F1" });
    expect(screen.queryByRole("dialog")).not.toBeInTheDocument();
    fireEvent.keyDown(window, { key: "F1" });
    fireEvent.click(screen.getByRole("button", { name: "Terminé" }));
    expect(screen.queryByRole("dialog")).not.toBeInTheDocument();
  });

  it("SHV-210, KSV-040: the entry 'Keyboard shortcuts' opens it; what is typed stays", async () => {
    render(<View />);
    const field = screen.getByRole("textbox", { name: "Nom" });
    fireEvent.change(field, { target: { value: "Épargne" } });
    fireEvent.click(screen.getByRole("button", { name: "Raccourcis clavier" }));
    expect(screen.getByRole("dialog", { name: "Raccourcis clavier" })).toBeInTheDocument();
    fireEvent.click(screen.getByRole("button", { name: "Terminé" }));
    expect(field).toHaveValue("Épargne");
  });
});
