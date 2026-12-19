import type { ReactNode } from "react";

/** A labelled choice of the dialog, its error under it. */
export function Choice({
  label,
  htmlFor,
  error,
  wide,
  children,
}: {
  label: string;
  htmlFor?: string;
  error?: string;
  wide?: boolean;
  children: ReactNode;
}) {
  return (
    <div className={wide ? "col-span-2" : undefined}>
      <label htmlFor={htmlFor} className="mb-1 block text-small font-medium">
        {label}
      </label>
      {children}
      {error && <p className="mt-1 text-small text-negative">{error}</p>}
    </div>
  );
}
