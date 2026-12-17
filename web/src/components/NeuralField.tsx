import { useEffect, useRef } from 'react';

// Paint the distant, out-of-focus fibers once per resize. Only the foreground
// brain and its signals need to be drawn on every frame.
function paint(canvas: HTMLCanvasElement) {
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
  let state = 8195;
  const rand = () => ((state = (Math.imul(state, 1664525) + 1013904223) >>> 0) / 4294967296);
  const hues = ['#238eff', '#1571fc', '#834ffa', '#ff8c40', '#26d2ff'];
  function mote(x: number, y: number, size: number, color: string, brightness: number) {
    const glow = ctx.createRadialGradient(x, y, 0, x, y, size);
    glow.addColorStop(0, color);
    glow.addColorStop(.16, color + '91');
    glow.addColorStop(.48, color + '2e');
    glow.addColorStop(1, color + '00');
    ctx.globalAlpha = brightness;
    ctx.fillStyle = glow;
    ctx.fillRect(x-size, y-size, 2*size, 2*size);
  }
  // Fine axon bundles branch outward behind the HUD. A strand has
  // many off-axis fibers but they meet at the same glowing synapses.
  function dendrite(x: number, y: number, angle: number, length: number, depth: number, hue: string) {
    const ex = x + Math.cos(angle)*length;
    const ey = y + Math.sin(angle)*length;
    const bend = (rand()-.5)*length*.55;
    const cx = (ex+x)*.5 - Math.sin(angle)*bend;
    const cy = (ey+y)*.5 + Math.cos(angle)*bend;
    ctx.strokeStyle = hue;
    for (let i=0; i<6; i++) {
      const jitter = length*.235;
      const ax = cx+(rand()-.5)*jitter;
      const ay = cy+(rand()-.5)*jitter;
      ctx.lineWidth = i===0 ? 4 : .34 + rand()*.69;
      ctx.globalAlpha = i===0 ? .037 : .057 + rand()*.13;
      ctx.beginPath();
      ctx.moveTo(x, y);
      ctx.quadraticCurveTo(ax,ay,ex,ey);
      ctx.stroke();
      for (let j=0; j<2; j++) {
        const t = rand(), r = 1-t;
        mote(r*r*x+2*t*r*ax+t*t*ex, r*r*y+2*t*r*ay+t*t*ey, .8+rand()*3, hue, .47);
      }
    }
    const flare = rand() < .21 ? hues[3] : hue;
    mote(ex, ey, 8+rand()*14, flare, .32);
    mote(ex, ey, 1+rand()*5, flare, .98);
    if (depth>0) {
      dendrite(ex,ey,angle+(rand()-.5)*1.03,length*(.63+rand()*.32),depth-1,hue);
      dendrite(ex,ey,angle+(rand()-.5)*2.85,length*(.48+rand()*.34),depth-1,hues[Math.floor(rand()*5)]);
    }
  }
  for (let i=0; i<14; i++) {
    const angle = i*Math.PI/7 + .11;
    const x = w*.5 + w*.166*Math.cos(angle);
    const y = h*.48 + h*.238*Math.sin(angle);
    dendrite(x,y,angle,(.095+.07*rand())*Math.sqrt(w*h),3,hues[i%5]);
  }
  for (let i=0; i<580; i++) {
    mote(w*rand(),h*rand(),.7+rand()**5*6,hues[i%5],.13+rand()*.54);
  }
}

export function NeuralField() {
  const host = useRef<HTMLCanvasElement>(null);
  useEffect(() => {
    const canvas = host.current;
    if (!canvas) return;
    const watcher = new ResizeObserver(() => paint(canvas));
    watcher.observe(canvas);
    return () => watcher.disconnect();
  }, []);
  return <canvas className="neural-field" aria-hidden="true" ref={host} />;
}
