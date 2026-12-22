import { Vector2, Vector3 } from 'three';
import { makeSculpture } from './cortexMaterials';
import { colorsFor, stroke, type BrainPalette } from './cortexGlow';
import { createMemoryMap, type ProjectedMarker } from './memoryMap';

const START_YAW = -0.095;
const START_PITCH = 0.035;
const tilt = (value: number) => Math.min(0.93, Math.max(-0.93, value));
const zero = new Vector2();

// Unit mass, stiffness 100, damping 10. Substeps keep a fast reversal or a
// delayed frame from injecting energy into the spring.
export function spring(p: Vector2, velocity: Vector2, target: Vector2, dt: number) {
  while (dt > 0) {
    const step = Math.min(1 / 120, dt);
    velocity.x += (100 * (target.x - p.x) - 10 * velocity.x) * step;
    velocity.y += (100 * (target.y - p.y) - 10 * velocity.y) * step;
    p.addScaledVector(velocity, step);
    dt -= step;
  }
  if (p.distanceToSquared(target) + velocity.lengthSq() < 0.0001) {
    p.copy(target);
    velocity.set(0, 0);
  }
}

interface SceneOptions {
  canvas: HTMLCanvasElement;
  surface: HTMLElement;
  layer: HTMLElement;
  palette: BrainPalette;
  paused: boolean;
  zoom: () => number;
  preview: () => HTMLButtonElement | null;
  onStart: () => void;
  onDrag: () => void;
  onProject: (points: ProjectedMarker[]) => void;
  pan: (dx: number, dy: number) => void;
}

export function createCortexScene(options: SceneOptions) {
  const { canvas, surface, layer } = options;
  const ctx = canvas.getContext('2d')!;
  const reduced = window.matchMedia('(prefers-reduced-motion: reduce)');
  const threads = makeSculpture();
  const map = createMemoryMap(layer, threads);
  let colors = colorsFor(options.palette);
  let paused = options.paused;
  let width = 0,
    height = 0,
    size = 0,
    unit = 1,
    ratio = 1;
  let frame = 0,
    last = 0,
    time = 0;
  let yaw = START_YAW,
    pitch = START_PITCH,
    spin = 0;
  let drag: { id: number; x: number; y: number; time: number; moved: boolean } | undefined;
  type Branch = NonNullable<ReturnType<typeof map.live.get>>;
  let held: Branch | undefined;
  const origin = new Vector3(),
    position = new Vector3();
  const pull = new Vector2(),
    body = new Vector2();
  const pullVelocity = new Vector2(),
    bodyVelocity = new Vector2();
  const lag = new Vector2(),
    lagVelocity = new Vector2();
  let sin = 0,
    cos = 1,
    sx = 0,
    cx = 1,
    float = 0;
  const moving = () => !paused && !reduced.matches;

  // Model points, their branch tips, and button centers all use this camera.
  // Pivot at the brain's center. The lower nerve roots trail a turn and hang
  // under gravity while the cortex pitches toward the viewer.
  function project(p: Vector3, out: Vector3) {
    const flex = Math.min(1, Math.max(0, (p.y + 220) / 455));
    const x = cos * p.x + sin * p.z;
    const z = cos * p.z - sin * p.x;
    const depth = z + (z * (cx - 1) + (p.y + 286) * sx) * (1 - flex);
    const y = p.y + ((p.y + 286) * (cx - 1) - z * sx) * (1 - flex);
    const scale = (unit * 2100) / (2100 - depth);
    const falloff = pull.equals(body) ? 0 : Math.exp(-p.distanceToSquared(origin) / 52000);
    const dx = body.x + (pull.x - body.x) * falloff;
    const dy = body.y + (pull.y - body.y) * falloff;
    const wave = flex * Math.sin(1.25 * time - p.y * 0.009 + p.x * 0.002);
    return out.set(
      (x + 11 * wave + flex * lag.x) * scale + dx,
      (y + float + flex * lag.y + 4 * wave) * scale + dy,
      depth,
    );
  }

  function render(dt: number) {
    if (!width || !height || !size) return;
    const motion = moving();
    const free = !drag && !options.preview() && options.zoom() === 1;
    if (motion) {
      if (free) {
        time += dt;
        yaw += spin * dt;
        spin *= Math.exp(-9 * dt);
      } else if (!drag) spin = 0;
      if (!held) spring(pull, pullVelocity, zero, dt);
      spring(body, bodyVelocity, held ? pull : zero, dt);
      spring(lag, lagVelocity, zero, dt);
    } else {
      if (!held) pull.copy(zero);
      body.copy(pull);
      lag.copy(zero);
      for (const v of [pullVelocity, bodyVelocity, lagVelocity]) v.copy(zero);
      spin = 0;
    }
    const heading = yaw + 0.086 * Math.sin(0.49 * time);
    const angle = pitch + 0.038 * Math.sin(0.71 * time);
    sin = Math.sin(heading);
    cos = Math.cos(heading);
    sx = Math.sin(angle);
    cx = Math.cos(angle);
    float = 7 * Math.sin(1.1 * time);
    ctx.setTransform(ratio, 0, 0, ratio, canvas.width / 2, canvas.height / 2);
    ctx.clearRect(-width / 2 - 1, -height / 2 - 1, width + 2, height + 2);
    ctx.globalCompositeOperation = 'lighter';
    ctx.lineJoin = 'round';
    ctx.lineCap = 'round';
    const thickness = Math.max(0.4, Math.min(0.68, unit * 0.72));
    for (const thread of threads) {
      const points = thread.points;
      let depth = 0;
      ctx.beginPath();
      for (const p of points) {
        project(p, position);
        ctx.lineTo(position.x, position.y);
        depth += position.z;
      }
      const facing = Math.min(1, Math.max(0, 0.52 + depth / points.length / 352));
      const lit = map.active.has(thread) || held?.thread === thread;
      const nerve = thread.region === 'nerve';
      const cord = thread.region === 'spine';
      const intensity = nerve ? 0.28 + 0.48 * facing : 0.22 + 0.66 * facing;
      const color = colors[thread.color];
      stroke(ctx, color, thickness * thread.weight * (lit ? 1.4 : 1), lit ? 1 : intensity);
      // Batch the fine paths in a bundle into one stroke. Only the central
      // thread hosts memory branches, regardless of the number of fibers.
      ctx.lineWidth = thickness * (nerve ? 0.48 : cord ? 0.56 : 0.68);
      ctx.globalAlpha = (lit ? 0.9 : intensity) * (nerve ? 0.61 : cord ? 0.68 : 0.79);
      ctx.beginPath();
      for (const fiber of thread.fibers) {
        project(fiber[0], position);
        ctx.moveTo(position.x, position.y);
        project(fiber[1], position);
        for (let i = 2; i < fiber.length; i++) {
          const x = position.x;
          const y = position.y;
          project(fiber[i], position);
          ctx.quadraticCurveTo(x, y, (x + position.x) / 2, (y + position.y) / 2);
        }
        ctx.lineTo(position.x, position.y);
      }
      ctx.stroke();
      // Tiny glints stay locked to strand junctions. Memory markers have
      // a larger white core and halo, and are the only selectable dots.
      ctx.fillStyle = color;
      ctx.globalAlpha = Math.min(1, intensity * (nerve ? 1.9 : 1.25));
      const glint = Math.max(0.86, Math.min(1.65, unit * 1.8));
      for (let i = 0; i < points.length; i += 7) {
        project(points[i], position);
        ctx.fillRect(position.x - glint / 2, position.y - glint / 2, glint, glint);
      }
    }
    options.onProject(map.draw(ctx, project, size, colors, dt, motion, held));
  }

  function loop(now: number) {
    frame = 0;
    if (document.hidden) return;
    if (moving()) frame = requestAnimationFrame(loop);
    if (moving() && !drag && now - last < 1000 / 40) return;
    render(Math.min(0.08, (now - last) / 1000));
    last = now;
  }
  function refresh() {
    if (!frame) frame = requestAnimationFrame(loop);
  }
  function resize() {
    width = canvas.clientWidth;
    height = canvas.clientHeight;
    size = surface.clientWidth;
    unit = Math.min(height / 1000, width / 654);
    ratio = Math.min(2, Math.max(1.25, devicePixelRatio));
    canvas.width = Math.round(width * ratio);
    canvas.height = Math.round(height * ratio);
    render(0);
    refresh();
  }
  function reset() {
    yaw = START_YAW;
    pitch = START_PITCH;
    time = spin = 0;
    for (const v of [pull, pullVelocity, body, bodyVelocity, lag, lagVelocity]) v.copy(zero);
    refresh();
  }
  function onKey(event: KeyboardEvent) {
    if (event.ctrlKey || event.metaKey || event.altKey) return;
    const dx = Number(event.key === 'ArrowRight') - Number(event.key === 'ArrowLeft');
    const dy = Number(event.key === 'ArrowDown') - Number(event.key === 'ArrowUp');
    if (!dx && !dy) return;
    if (options.zoom() > 1) options.pan(-40 * dx, -40 * dy);
    else {
      yaw += dx * 0.16;
      pitch = tilt(pitch + dy * 0.12);
    }
    spin = 0;
    event.preventDefault();
    refresh();
  }
  function grab(event: PointerEvent) {
    if (!event.isPrimary || event.button !== 0 || !(event.target instanceof Element)) return;
    const button = event.target.closest('button');
    if (!button && options.zoom() > 1) return;
    held = button ? map.live.get(button) : undefined;
    if (held) {
      origin.copy(held.tip);
      pull.copy(body);
      pullVelocity.copy(zero);
    }
    options.onStart();
    (button ?? event.target).setPointerCapture(event.pointerId);
    drag = { id: event.pointerId, x: event.clientX, y: event.clientY, time: event.timeStamp, moved: false };
    spin = 0;
  }
  function move(event: PointerEvent) {
    if (!drag || event.pointerId !== drag.id) return;
    const dx = event.clientX - drag.x,
      dy = event.clientY - drag.y;
    if (!drag.moved) {
      if (Math.hypot(dx, dy) < 5) return;
      drag.moved = true;
      surface.setAttribute('data-dragging', '');
      options.onDrag();
    }
    if (held) {
      pull.x += dx / options.zoom();
      pull.y += dy / options.zoom();
    } else {
      const angle = (dx * Math.PI * 2) / size;
      yaw += angle;
      pitch = tilt(pitch + (dy * 3.2) / height);
      lag.x = Math.max(-95, Math.min(95, lag.x - angle * 83));
      lag.y = Math.max(-58, Math.min(58, lag.y - (dy / unit) * 0.56));
      spin = Math.max(-2, Math.min(2, (angle * 1000) / Math.max(10, event.timeStamp - drag.time)));
    }
    drag.x = event.clientX;
    drag.y = event.clientY;
    drag.time = event.timeStamp;
    refresh();
  }
  function drop(event: PointerEvent) {
    if (!drag || event.pointerId !== drag.id) return;
    if (event.timeStamp - drag.time > 65) spin = 0;
    drag = held = undefined;
    surface.removeAttribute('data-dragging');
    refresh();
  }
  const observer = new ResizeObserver(resize);
  observer.observe(canvas);
  canvas.addEventListener('keydown', onKey);
  surface.addEventListener('pointerdown', grab);
  surface.addEventListener('pointermove', move);
  surface.addEventListener('lostpointercapture', drop);
  surface.addEventListener('pointercancel', drop);
  surface.addEventListener('pointerup', drop);
  document.addEventListener('visibilitychange', refresh);
  reduced.addEventListener('change', refresh);
  resize();
  return {
    reset,
    sync() {
      map.sync();
      render(0);
      refresh();
    },
    illuminate() {
      map.illuminate();
      refresh();
    },
    configure(palette: BrainPalette, stop: boolean) {
      colors = colorsFor(palette);
      paused = stop;
      refresh();
    },
    dispose() {
      observer.disconnect();
      cancelAnimationFrame(frame);
      canvas.removeEventListener('keydown', onKey);
      surface.removeEventListener('pointerdown', grab);
      surface.removeEventListener('pointermove', move);
      surface.removeEventListener('lostpointercapture', drop);
      surface.removeEventListener('pointercancel', drop);
      surface.removeEventListener('pointerup', drop);
      document.removeEventListener('visibilitychange', refresh);
      reduced.removeEventListener('change', refresh);
    },
  };
}
