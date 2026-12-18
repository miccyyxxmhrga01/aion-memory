import { useLayoutEffect, useRef, useState } from 'react';

const MAX_ZOOM = 4;
const clamp = (value: number, limit: number) => Math.max(-limit, Math.min(limit, value));

// Pan in fractions of the artwork's width so a resize preserves the focal point.
export function useMapZoom() {
  const viewport = useRef<HTMLDivElement>(null);
  const art = useRef<HTMLDivElement>(null);
  const view = useRef({ scale: 1, x: 0, y: 0 });
  const [zoom, setZoom] = useState(1);

  function apply(scale: number, x: number, y: number) {
    const element = art.current;
    if (!element) return;
    // Let an outermost node reach the center at 2× and above.
    const limit = Math.min(scale - 1, scale / 2);
    x = clamp(x, limit);
    y = clamp(y, limit);
    view.current = { scale, x, y };
    element.style.transform = `translate(${x * 100}%, ${y * 100}%) scale(${scale})`;
    element.style.setProperty('--inverse', String(1 / scale));
    setZoom(scale);
  }

  function zoomBy(factor: number, point?: { clientX: number; clientY: number }) {
    const bounds = art.current!.getBoundingClientRect();
    const { scale, x, y } = view.current;
    const next = Math.min(MAX_ZOOM, Math.max(1, scale * factor));
    const dx = point ? (point.clientX - bounds.left) / bounds.width - .5 : -x / scale;
    const dy = point ? (point.clientY - bounds.top) / bounds.height - .5 : -y / scale;
    apply(next, x + dx * (scale - next), y + dy * (scale - next));
  }

  function center(button: HTMLElement, scale = view.current.scale) {
    const bounds = art.current!.getBoundingClientRect();
    const rect = button.getBoundingClientRect();
    const x = (rect.left + rect.width / 2 - bounds.left) / bounds.width - .5;
    const y = (rect.top + rect.height / 2 - bounds.top) / bounds.height - .5;
    apply(scale, -x * scale, -y * scale);
  }

  function pan(dx: number, dy: number) {
    const { scale, x, y } = view.current;
    const size = art.current!.clientWidth;
    apply(scale, x + dx / size, y + dy / size);
  }

  useLayoutEffect(() => {
    const region = viewport.current!;
    function wheel(event: WheelEvent) {
      event.preventDefault();
      const delta = event.deltaY * (event.deltaMode === 1 ? 16 : 1);
      zoomBy(Math.exp(-clamp(delta, 240) * .002), event);
    }
    region.addEventListener('wheel', wheel, { passive: false });
    return () => region.removeEventListener('wheel', wheel);
  }, []);

  return { viewport, art, view, zoom, zoomBy, center, pan, reset: () => apply(1, 0, 0) };
}
