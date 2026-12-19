import type { TextareaHTMLAttributes } from "react";

/** A dialog's field of several lines. */
export function TextArea({
  className = "",
  ...props
}: TextareaHTMLAttributes<HTMLTextAreaElement> & { id: string }) {
  return (
    <textarea
      className={`h-14 w-full rounded-ui border border-transparent bg-field px-2.5 py-1.5 text-text outline-none focus:border-accent focus:ring-3 focus:ring-ring aria-invalid:border-negative ${className}`}
      {...props}
    />
  );
}
