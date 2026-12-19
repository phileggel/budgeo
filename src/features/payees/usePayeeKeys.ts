import { type RefObject, useEffect } from "react";
import type { PayeeId, PayeeSummary } from "../../bindings";
import { useDialogOpen } from "../../ui/Dialog";

/** The view's keys while no menu or dialog is open (PYV, UXC-080, UXC-240). */
export function usePayeeKeys({
  open,
  current,
  ids,
  searchField,
  setMessage,
  setSelected,
  setText,
  startNew,
  startChange,
  startMerge,
  remove,
}: {
  open: unknown;
  current: PayeeSummary | null;
  ids: PayeeId[];
  searchField: RefObject<HTMLInputElement | null>;
  setMessage: (message: string | null) => void;
  setSelected: (id: PayeeId) => void;
  setText: (text: string) => void;
  startNew: () => void;
  startChange: (payee: PayeeSummary) => void;
  startMerge: (payee: PayeeSummary) => void;
  remove: (payee: PayeeSummary) => Promise<void>;
}) {
  const dialogOpen = useDialogOpen();
  useEffect(() => {
    if (open || dialogOpen) return;
    function onKey(event: KeyboardEvent) {
      // KSV-040: the keyboard help changes nothing in the view, its message included.
      if (event.key === "F1") return;
      // UXC-240: the view's message stays until the next key.
      setMessage(null);
      const k = event.key.toLowerCase();
      const inSearch = event.target === searchField.current;
      const plain = !event.ctrlKey && !event.altKey && !event.metaKey && !event.shiftKey;
      const handled = () => event.preventDefault();
      if (event.ctrlKey && k === "n") {
        handled();
        startNew();
      } else if (event.ctrlKey && k === "f") {
        // PYV-100.
        handled();
        searchField.current?.focus();
      } else if (event.ctrlKey && k === "m") {
        handled();
        if (current) startMerge(current);
      } else if (event.key === "F2") {
        handled();
        if (current) startChange(current);
      } else if (plain && (k === "arrowup" || k === "arrowdown")) {
        // UXC-080; PYV-290 in the search field too.
        handled();
        const index = current ? ids.indexOf(current.payee_id) : -1;
        const next = k === "arrowup" ? Math.max(0, index - 1) : Math.min(ids.length - 1, index + 1);
        if (ids[next]) setSelected(ids[next]);
      } else if (inSearch && event.key === "Escape") {
        // PYV-120: the search emptied, the selection kept.
        handled();
        setText("");
      } else if (!inSearch && event.key === "Delete") {
        // PYV-090; PYV-290: in the search field, Delete edits the text.
        handled();
        if (current) void remove(current);
      }
    }
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [
    open,
    dialogOpen,
    current,
    ids,
    searchField,
    setMessage,
    setSelected,
    setText,
    startNew,
    startChange,
    startMerge,
    remove,
  ]);
}
