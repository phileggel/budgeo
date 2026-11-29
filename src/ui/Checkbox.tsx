import type { InputHTMLAttributes } from "react";

/** A checkbox with its label beside it; the label's layout comes from `className`. */
export function Checkbox({
  label,
  className = "",
  ...props
}: Omit<InputHTMLAttributes<HTMLInputElement>, "type"> & { label: string }) {
  return (
    <label className={`flex items-center gap-1.5 ${className}`}>
      <input {...props} type="checkbox" />
      {label}
    </label>
  );
}
