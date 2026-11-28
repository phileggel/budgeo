import { type InputHTMLAttributes, useId } from "react";

/** A labelled one-line field; its error, when given, is shown under it and describes it. */
export function TextField({
  label,
  error,
  id,
  className = "",
  ...props
}: InputHTMLAttributes<HTMLInputElement> & { label: string; error?: string }) {
  const generated = useId();
  const fieldId = id ?? generated;
  const errorId = `${fieldId}-error`;
  return (
    <div className={className}>
      <label htmlFor={fieldId} className="mb-1 block text-xs text-muted">
        {label}
      </label>
      <input
        {...props}
        id={fieldId}
        aria-invalid={error ? true : undefined}
        aria-describedby={error ? errorId : undefined}
        className={`h-row w-full rounded-ui border bg-surface px-2 text-text outline-hidden focus:border-accent focus:outline-2 focus:outline-solid focus:outline-accent-soft ${error ? "border-negative" : "border-line-strong"}`}
      />
      {error && (
        <p id={errorId} className="mt-1 text-small text-negative">
          {error}
        </p>
      )}
    </div>
  );
}
