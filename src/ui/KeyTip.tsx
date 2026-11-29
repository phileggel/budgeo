import { type ReactNode, useEffect, useLayoutEffect, useRef, useState } from "react";
import { Kbd } from "./Kbd";

/** How long the pointer rests on a control before its tooltip shows (UXC-520). */
export const KEY_TIP_DELAY = 500;

/**
 * A control whose action has a key of its own, with a tooltip that shows the action and the
 * key once the pointer rests on it (UXC-520). The control itself shows no key (UXC-510). The
 * tooltip stays inside the window, and goes as soon as the control is pressed.
 */
export function KeyTip({
  label,
  keys,
  children,
  className = "",
}: {
  label: string;
  keys: string[];
  children: ReactNode;
  className?: string;
}) {
  const [shown, setShown] = useState(false);
  const [flip, setFlip] = useState({ up: false, left: false });
  const timer = useRef<ReturnType<typeof setTimeout> | null>(null);
  const tip = useRef<HTMLSpanElement>(null);

  function stop() {
    if (timer.current) clearTimeout(timer.current);
    timer.current = null;
  }

  function hide() {
    stop();
    setShown(false);
    setFlip({ up: false, left: false });
  }

  useEffect(
    () => () => {
      if (timer.current) clearTimeout(timer.current);
    },
    [],
  );

  // Above the control when it would leave the window below, right-aligned when on the right.
  useLayoutEffect(() => {
    if (!shown || !tip.current) return;
    const rect = tip.current.getBoundingClientRect();
    setFlip({ up: rect.bottom > window.innerHeight, left: rect.right > window.innerWidth });
  }, [shown]);

  return (
    // biome-ignore lint/a11y/noStaticElementInteractions: the tooltip follows the pointer only (UXC-520)
    <span
      className={`relative inline-flex ${className}`}
      onMouseEnter={() => {
        stop();
        timer.current = setTimeout(() => setShown(true), KEY_TIP_DELAY);
      }}
      onMouseLeave={hide}
      onMouseDown={hide}
      onClickCapture={hide}
    >
      {children}
      {shown && (
        <span
          ref={tip}
          role="tooltip"
          className={`absolute z-30 flex items-center gap-2 rounded-ui border border-line-strong bg-surface-2 px-2 py-1 text-xs whitespace-nowrap text-text shadow-lg ${flip.up ? "bottom-full mb-1" : "top-full mt-1"} ${flip.left ? "right-0" : "left-0"}`}
        >
          {label}
          <span className="flex gap-0.5">
            {keys.map((key) => (
              <Kbd key={key}>{key}</Kbd>
            ))}
          </span>
        </span>
      )}
    </span>
  );
}
