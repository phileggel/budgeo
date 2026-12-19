import { fireEvent, render, screen } from "@testing-library/react";
import { StrictMode, useState } from "react";
import { Amount } from "./Amount";
import { Button } from "./Button";
import { Dialog } from "./Dialog";
import { IconButton } from "./IconButton";
import { Input } from "./Input";
import { Kbd } from "./Kbd";
import { PlainButton } from "./PlainButton";
import { Select } from "./Select";
import { StatusBadge } from "./StatusBadge";
import { TextArea } from "./TextArea";
import { TextField } from "./TextField";

/** Finds a text whatever the spaces Intl puts in it (U+202F, U+00A0). */
const amount = (text: string) =>
  screen.getByText(
    (_, element) =>
      element?.hasAttribute("data-tone") === true &&
      element.textContent?.replace(/\s/g, " ") === text,
  );

describe("Graphite components (#16)", () => {
  it("a button shows its label and its kind, and acts on a click", () => {
    const act = vi.fn();
    render(
      <Button variant="primary" onClick={act}>
        Créer
      </Button>,
    );
    const button = screen.getByRole("button", { name: "Créer" });
    expect(button).toHaveAttribute("data-variant", "primary");
    expect(button).toHaveAttribute("type", "button");
    fireEvent.click(button);
    expect(act).toHaveBeenCalledTimes(1);
  });

  it("a disabled button does not act", () => {
    const act = vi.fn();
    render(
      <Button disabled onClick={act}>
        Créer
      </Button>,
    );
    fireEvent.click(screen.getByRole("button", { name: "Créer" }));
    expect(act).not.toHaveBeenCalled();
  });

  it("an icon button is named by its label, keeps its id and acts on a click", () => {
    const act = vi.fn();
    render(
      <IconButton id="shell-navigation-open" aria-label="Ouvrir" onClick={act}>
        »
      </IconButton>,
    );
    const button = screen.getByRole("button", { name: "Ouvrir" });
    expect(button.id).toBe("shell-navigation-open");
    fireEvent.click(button);
    expect(act).toHaveBeenCalledOnce();
  });

  it("a select keeps its id, shows its options and reports the one chosen", () => {
    const choose = vi.fn();
    render(
      <Select id="accounts-dialog-type" aria-label="Type" onChange={(e) => choose(e.target.value)}>
        <option value="checking">Courant</option>
        <option value="savings">Épargne</option>
      </Select>,
    );
    const select = screen.getByRole("combobox", { name: "Type" });
    expect(select.id).toBe("accounts-dialog-type");
    fireEvent.change(select, { target: { value: "savings" } });
    expect(choose).toHaveBeenCalledWith("savings");
  });

  it("a text area keeps its id and takes several lines", () => {
    render(<TextArea id="accounts-dialog-note" aria-label="Note" defaultValue={"un\ndeux"} />);
    const area = screen.getByRole("textbox", { name: "Note" });
    expect(area.id).toBe("accounts-dialog-note");
    expect((area as HTMLTextAreaElement).value).toBe("un\ndeux");
  });

  it("a plain field and a plain button keep their id and act", () => {
    const act = vi.fn();
    render(
      <>
        <Input id="payees-list-search" aria-label="Rechercher" onChange={act} />
        <PlainButton id="transactions-view-back" onClick={act}>
          Comptes
        </PlainButton>
      </>,
    );
    const field = screen.getByRole("textbox", { name: "Rechercher" });
    expect(field.id).toBe("payees-list-search");
    fireEvent.change(field, { target: { value: "boul" } });
    const button = screen.getByRole("button", { name: "Comptes" });
    expect(button.id).toBe("transactions-view-back");
    expect(button.getAttribute("type")).toBe("button");
    fireEvent.click(button);
    expect(act).toHaveBeenCalledTimes(2);
  });

  it("a key hint shows its key", () => {
    render(<Kbd>Ctrl</Kbd>);
    expect(screen.getByText("Ctrl").tagName).toBe("KBD");
  });

  it("a status badge shows its text", () => {
    render(<StatusBadge>Clôturé</StatusBadge>);
    expect(screen.getByText("Clôturé")).toBeInTheDocument();
  });

  it("a field is named by its label and shows its error", () => {
    render(<TextField label="Nom" defaultValue="" error="Saisissez un nom." />);
    const field = screen.getByRole("textbox", { name: "Nom" });
    expect(field).toHaveAttribute("aria-invalid", "true");
    expect(field).toHaveAccessibleDescription("Saisissez un nom.");
  });

  it("a field without an error is not marked invalid, and keeps the id it is given", () => {
    render(<TextField label="Nom" id="accounts-dialog-name" defaultValue="" />);
    const field = screen.getByRole("textbox", { name: "Nom" });
    expect(field).toHaveAttribute("id", "accounts-dialog-name");
    expect(field).not.toHaveAttribute("aria-invalid");
    expect(field).not.toHaveAccessibleDescription();
  });

  it("an income shows in green with a plus", () => {
    render(<Amount amount={248_650_000} kind="flow" />);
    expect(amount("+2 486,50 €")).toHaveAttribute("data-tone", "positive");
  });

  it("an expense shows in the text colour with a minus", () => {
    render(<Amount amount={-1_234_000} kind="flow" />);
    expect(amount("−12,34 €")).toHaveAttribute("data-tone", "neutral");
  });

  it("a negative balance shows in red, a positive one with no sign", () => {
    render(
      <>
        <Amount amount={-34_210_000} kind="balance" />
        <Amount amount={8_000_000} kind="balance" />
      </>,
    );
    expect(amount("−342,10 €")).toHaveAttribute("data-tone", "negative");
    expect(amount("80,00 €")).toHaveAttribute("data-tone", "neutral");
  });

  it("UXC-335-E1, UXC-335-E3, UXC-335-E4: an amount shows rounded to the cent, a half cent away from zero", () => {
    render(
      <>
        <Amount amount={-1_524_490} kind="flow" />
        <Amount amount={1_524_500} kind="flow" />
        <Amount amount={-1_524_500} kind="balance" />
      </>,
    );
    expect(amount("−15,24 €")).toBeInTheDocument();
    expect(amount("+15,25 €")).toBeInTheDocument();
    expect(amount("−15,25 €")).toBeInTheDocument();
  });

  it("UXC-335-E2: an amount that rounds to zero shows as zero, not as negative", () => {
    render(<Amount amount={-400} kind="balance" />);
    expect(amount("0,00 €")).toHaveAttribute("data-tone", "neutral");
  });

  it("a zero shows no sign, in the text colour", () => {
    render(<Amount amount={0} kind="flow" />);
    expect(amount("0,00 €")).toHaveAttribute("data-tone", "neutral");
  });
});

/** A view with one button that opens a dialog whose field takes the focus (UXC-010). */
function Opener() {
  const [open, setOpen] = useState(false);
  return (
    <>
      <button type="button" onClick={() => setOpen(true)}>
        Ouvrir
      </button>
      {open && (
        <Dialog
          title="Nom"
          actions={
            <button type="button" onClick={() => setOpen(false)}>
              Annuler
            </button>
          }
        >
          {/* biome-ignore lint/a11y/noAutofocus: the field takes the focus on opening (UXC-010) */}
          <input aria-label="Nom" autoFocus />
        </Dialog>
      )}
    </>
  );
}

describe("Dialog (#66)", () => {
  it("gives the focus back to what had it once it closes (UXC-030)", () => {
    render(<Opener />);
    const opener = screen.getByRole("button", { name: "Ouvrir" });
    opener.focus();
    fireEvent.click(opener);
    expect(screen.getByRole("textbox", { name: "Nom" })).toHaveFocus();
    fireEvent.click(screen.getByRole("button", { name: "Annuler" }));
    expect(opener).toHaveFocus();
  });

  it("keeps the focus on the dialog's field under StrictMode's second mount (UXC-010)", () => {
    render(
      <StrictMode>
        <Opener />
      </StrictMode>,
    );
    const opener = screen.getByRole("button", { name: "Ouvrir" });
    opener.focus();
    fireEvent.click(opener);
    expect(screen.getByRole("textbox", { name: "Nom" })).toHaveFocus();
    fireEvent.click(screen.getByRole("button", { name: "Annuler" }));
    expect(opener).toHaveFocus();
  });
});
