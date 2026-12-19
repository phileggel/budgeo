import type { TextareaHTMLAttributes } from "react";

/** A dialog's field of several lines. */
export function TextArea({
  className = "",
  ...props
}: TextareaHTMLAttributes<HTMLTextAreaElement> & { id: string }) {
  return (
    <textarea
      className={`h-14 w-full rounded-ui border border-line-strong bg-surface px-2 py-1.5 text-text outline-none focus:border-accent ${className}`}
      {...props}
    />
  );
}
