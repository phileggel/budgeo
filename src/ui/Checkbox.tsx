import { Check } from "lucide-react";
import type { InputHTMLAttributes } from "react";

/** A checkbox drawn in Budgeo's colours, its label beside it; `className` lays out the label. */
export function Checkbox({
  label,
  className = "",
  ...props
}: Omit<InputHTMLAttributes<HTMLInputElement>, "type"> & { label: string }) {
  return (
    <label className={`flex items-center gap-2 ${className}`}>
      <span className="relative grid h-4 w-4 shrink-0 place-items-center">
        <input
          {...props}
          type="checkbox"
          className="peer h-4 w-4 appearance-none rounded-[5px] border border-mark bg-raised checked:border-accent checked:bg-accent disabled:opacity-50 focus-visible:ring-3 focus-visible:ring-ring"
        />
        <Check
          aria-hidden
          size={12}
          strokeWidth={3}
          className="pointer-events-none absolute hidden text-on-accent peer-checked:block"
        />
      </span>
      {label}
    </label>
  );
}
