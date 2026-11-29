/**
 * Drops the click that follows a mousedown which already did what the gesture means (closing a
 * menu, UXC-420; keeping a name typed in place, UXC-480), so that the click does nothing else.
 * A key, or the next mousedown, ends the wait: a click they bring is never dropped.
 */
export function swallowNextClick() {
  function stop(event: MouseEvent) {
    event.preventDefault();
    event.stopPropagation();
    end();
  }
  function end() {
    window.removeEventListener("click", stop, true);
    window.removeEventListener("keydown", end, true);
    window.removeEventListener("pointerup", later, true);
  }
  // A click comes right after its release, or never: the wait ends just after the release.
  function later() {
    setTimeout(end);
  }
  window.addEventListener("click", stop, true);
  window.addEventListener("keydown", end, true);
  window.addEventListener("pointerup", later, true);
  // Added during the mousedown that calls this, so that one does not end the wait.
  setTimeout(() => window.addEventListener("mousedown", end, { capture: true, once: true }));
}
