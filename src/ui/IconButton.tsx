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
      className={`grid h-7 w-7 place-items-center rounded-ui text-muted hover:bg-bg-hover hover:text-text disabled:opacity-40 disabled:hover:bg-transparent ${className}`}
      {...props}
    />
  );
}
