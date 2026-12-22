import { useEffect, useRef } from 'react';

export function NeuralField() {
  const field = useRef<HTMLCanvasElement>(null);
  useEffect(() => {
    const canvas = field.current;
    const ctx = canvas?.getContext('2d');
    if (!canvas || !ctx) return;
    const watcher = new ResizeObserver(() => {
      const { clientWidth: w, clientHeight: h } = canvas;
      const scale = Math.min(2, window.devicePixelRatio);
      canvas.width = Math.round(w * scale);
      canvas.height = Math.round(h * scale);
      ctx.scale(scale, scale);
      // Stable sky on resize with no animation work during a drag.
      let seed = 2836;
      const random = () => ((seed = (Math.imul(seed, 1664525) + 1013904223) >>> 0) / 4294967296);
      ctx.fillStyle = '#e2eeff';
      for (let i = 0; i < w * h / 2450; i++) {
        const size = .7 + .85 * random() ** 3;
        ctx.globalAlpha = .24 + .64 * random();
        ctx.fillRect(w * random(), h * random(), size, size);
      }
    });
    watcher.observe(canvas);
    return () => watcher.disconnect();
  }, []);
  return <canvas className="neural-field" ref={field} aria-hidden="true" />;
}
