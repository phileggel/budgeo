import type { InputHTMLAttributes, Ref } from "react";

/**
 * A field with no label or frame of its own, whose look its place gives: a name typed in a
 * row, a search, a filter, a combobox. A labelled field is a `TextField`.
 */
export function Input(
  props: InputHTMLAttributes<HTMLInputElement> & { id: string; ref?: Ref<HTMLInputElement> },
) {
  return <input {...props} />;
}
