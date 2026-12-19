import type { ButtonHTMLAttributes } from "react";

/**
 * A button that shows a sign alone, named by its `aria-label`: no border, in the muted text
 * colour until hovered.
 */
export function IconButton({
  className = "",
  type = "button",
  ...props
}: ButtonHTMLAttributes<HTMLButtonElement> & { "aria-label": string }) {
  return (
    <button
      type={type}
      className={`rounded-ui px-1.5 text-[15px] text-muted hover:bg-surface-2 hover:text-text disabled:opacity-40 disabled:hover:bg-transparent ${className}`}
      {...props}
    />
  );
}
