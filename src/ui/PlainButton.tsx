import type { ButtonHTMLAttributes, Ref } from "react";

/**
 * A button with no look of its own, which its place gives: a link-like text, a tab, a
 * navigation entry, a column's sort, a row's toggle. A button of a form or a dialog is a
 * `Button`; a sign alone, an `IconButton`.
 */
export function PlainButton({
  type = "button",
  ...props
}: ButtonHTMLAttributes<HTMLButtonElement> & { id: string; ref?: Ref<HTMLButtonElement> }) {
  return <button type={type} {...props} />;
}
