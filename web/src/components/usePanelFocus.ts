import { useLayoutEffect, useRef } from 'react';

// Keep the panel mounted for its exit transition, but take closed controls
// out of the tab order and give focus back to the original row or button.
export function usePanelFocus<T extends HTMLElement>(open: boolean) {
  const ref = useRef<T>(null);
  const opener = useRef<HTMLElement | null>(null);
  useLayoutEffect(() => {
    const panel = ref.current;
    if (!panel) return;
    panel.inert = !open;
    if (!open) {
      opener.current?.focus({ preventScroll: true });
      opener.current = null;
      return;
    }
    if (document.activeElement instanceof HTMLElement && !panel.contains(document.activeElement)) {
      opener.current = document.activeElement;
    }
    const first = panel.querySelector('input') ?? panel.querySelector('button');
    (first ?? panel).focus({ preventScroll: true });
  }, [open]);
  return ref;
}
