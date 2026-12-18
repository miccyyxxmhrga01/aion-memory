import { useEffect, useRef } from 'react';

// Render the two textures only on resize. CSS moves them independently behind
// the stationary mask, so the map never has to reproject nodes for the galaxy.
function paint(canvas: HTMLCanvasElement, stars: boolean) {
  const context = canvas.getContext('2d');
  if (!context) return;
  const ctx = context;
  const { clientWidth: w, clientHeight: h } = canvas;
  if (!w || !h) return;
  const scale = Math.min(1.6, window.devicePixelRatio, 2100 / Math.max(w, h));
  canvas.width = Math.round(w * scale);
  canvas.height = Math.round(h * scale);
  ctx.scale(scale, scale);
  ctx.globalCompositeOperation = 'lighter';
  let state = stars ? 2836 : 8195;
  const rand = () => ((state = (Math.imul(state, 1664525) + 1013904223) >>> 0) / 4294967296);

  function glow(x: number, y: number, radius: number, color: string, alpha: number) {
    const gradient = ctx.createRadialGradient(x, y, 0, x, y, radius);
    gradient.addColorStop(0, color);
    gradient.addColorStop(.4, color + '52');
    gradient.addColorStop(1, color + '00');
    ctx.globalAlpha = alpha;
    ctx.fillStyle = gradient;
    ctx.fillRect(x - radius, y - radius, radius * 2, radius * 2);
  }

  if (stars) {
    const radius = w / 2;
    const count = Math.min(14000, Math.round(w * h / 230));
    ctx.translate(radius, radius);
    for (let i = 0; i < count; i++) {
      // Scatter fine dust along three logarithmic arms among the field stars.
      const dust = i % 2 === 0;
      const r = Math.sqrt(.025 + .975 * rand());
      const angle = dust
        ? (i % 3) * Math.PI * 2 / 3 + 2.7 * Math.log(r) + (rand() + rand() - 1) * .47
        : rand() * Math.PI * 2;
      const x = radius * r * Math.cos(angle), y = radius * r * Math.sin(angle);
      const size = dust ? .55 + rand() * .86 : .55 + rand() ** 7 * 1.48;
      if (size > 1.85) glow(x, y, size * 5, '#78acff', .4);
      if (dust && i % 46 === 0) glow(x, y, radius * .09, '#5a74ff', .075);
      ctx.fillStyle = dust ? '#85afff' : '#dcf5ff';
      ctx.globalAlpha = .16 + rand() * (dust ? .5 : .74);
      ctx.fillRect(x - size / 2, y - size / 2, size, size);
    }
    return;
  }

  const length = Math.max(w, h);
  const depth = Math.min(w, h);
  if (h > w) {
    ctx.translate(w, 0);
    ctx.rotate(Math.PI / 2);
  }
  // Two fans of fine fibers disappear into the shadow of the orbit.
  // The particles sample the same curves, without large points that could
  // be mistaken for selectable memories.
  function fan(color: string, highlight: string, offset: number) {
    const end = length * .54;
    const start = -length * .06;
    const light = ctx.createLinearGradient(0, 0, end, 0);
    light.addColorStop(0, color + '55');
    light.addColorStop(.3, highlight);
    light.addColorStop(.6, color);
    light.addColorStop(1, color + '00');
    for (let i = 0; i < 120; i++) {
      const spread = (i / 119 - .5) * 2;
      const y0 = depth * (.72 + offset + spread * .26);
      const y1 = depth * (.13 + offset * .4 - spread * .14);
      const y2 = depth * (.98 - spread * .23);
      const y3 = depth * (.34 + spread * .08);
      const yAt = (t: number) => {
        const u = 1 - t;
        return u ** 3 * y0 + 3 * t * u * (u * y1 + t * y2) + t ** 3 * y3;
      };
      ctx.strokeStyle = light;
      ctx.lineWidth = i % 9 === 0 ? 1.1 : .48;
      ctx.globalAlpha = (.02 + rand() ** 4 * .13) * (1 - spread ** 2);
      ctx.beginPath();
      ctx.moveTo(start, y0);
      ctx.bezierCurveTo(length * .14, y1, length * .34, y2, end, y3);
      ctx.stroke();

      for (let j = 0; j < 24; j++) {
        const t = rand();
        const x = start + t * (end - start);
        const y = yAt(t) + (rand() - .5) * depth * .045;
        const size = .4 + rand() ** 4 * 1.15;
        ctx.fillStyle = light;
        ctx.globalAlpha = rand() * .67;
        ctx.fillRect(x, y, size, size);
      }
      if (i % 3 === 0) {
        const t = rand() * .7;
        glow(start + t * (end - start), yAt(t), depth * (.06 + rand() * .21), color, .085);
      }
    }
  }
  fan('#217aff', '#5fe7ff', .06);
  ctx.translate(length, depth);
  ctx.rotate(Math.PI);
  fan('#7654ff', '#e18fff', -.08);
}

export function NeuralField({ paused }: { paused: boolean }) {
  const field = useRef<HTMLDivElement>(null);
  useEffect(() => {
    const region = field.current;
    if (!region) return;
    const [light, stars] = region.querySelectorAll('canvas');
    const watcher = new ResizeObserver(() => {
      paint(light, false);
      paint(stars, true);
    });
    watcher.observe(region);
    return () => watcher.disconnect();
  }, []);
  return (
    <div className="neural-field" aria-hidden="true" data-paused={paused} ref={field}>
      <canvas className="galaxy-light" />
      <canvas className="galaxy-stars" />
    </div>
  );
}
