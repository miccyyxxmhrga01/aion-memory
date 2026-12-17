import { useEffect, useRef, useState } from 'react';
import * as THREE from 'three';
import { GLTFLoader } from 'three/examples/jsm/loaders/GLTFLoader.js';
import { createGlow } from './cortexGlow';
import { makeSculpture, signalState } from './cortexMaterials';

const MODEL = new URL('../assets/aion.glb', import.meta.url).href;
const START_YAW = .115;
const START_PITCH = .105;
const tilt = (angle: number) => THREE.MathUtils.clamp(angle, -.88, .94);

function release(root: THREE.Object3D) {
  const geometries = new Set<THREE.BufferGeometry>();
  const materials = new Set<THREE.Material>();
  root.traverse((item) => {
    if (item instanceof THREE.Mesh || item instanceof THREE.Points || item instanceof THREE.LineSegments) {
      geometries.add(item.geometry);
      for (const m of [item.material].flat()) materials.add(m);
    }
  });
  geometries.forEach((geometry) => geometry.dispose());
  materials.forEach((material) => material.dispose());
}

export function Cortex3D({ paused }: { paused: boolean }) {
  const host = useRef<HTMLCanvasElement>(null);
  const stopped = useRef(paused);
  const refresh = useRef<() => void>();
  const [failed, setFailed] = useState(false);
  const [ready, setReady] = useState(false);

  useEffect(() => {
    stopped.current = paused;
    refresh.current?.();
  }, [paused]);

  useEffect(() => {
    const canvas = host.current;
    if (!canvas || failed) return;
    const reduced = window.matchMedia('(prefers-reduced-motion: reduce)');
    const scene = new THREE.Scene();
    const camera = new THREE.PerspectiveCamera(30, 1, .1, 16);
    camera.position.set(0, -.045, 5.29);
    let renderer: THREE.WebGLRenderer;
    try {
      renderer = new THREE.WebGLRenderer({ canvas, alpha: true });
    } catch {
      setFailed(true);
      return;
    }
    const glow = createGlow(renderer);
    const clock = signalState();
    const aim = new THREE.Vector2();
    const focus = clock.focusPoint.value;
    const burst = clock.impulse.value;
    const fine = window.matchMedia('(hover: hover) and (pointer: fine)');
    let hovering = false;
    let disposed = false, loaded = false, dirty = true;
    let yaw = START_YAW, pitch = START_PITCH, velocity = 0;
    let drag: { id: number; x: number; y: number; t: number } | null = null;
    let frame = 0, last = 0;
    function draw(now: number) {
      frame = 0;
      if (!loaded || disposed || document.hidden) return;
      const moving = !stopped.current && !reduced.matches;
      if (moving) frame = requestAnimationFrame(draw);
      if (!dirty && now - last < 1000 / 36) return;
      const dt = Math.min(.1, (now - last) / 1000);
      last = now;
      const follow = moving ? 1 - Math.exp(-16 * dt) : 1;
      focus.x += (aim.x - focus.x) * follow;
      focus.y += (aim.y - focus.y) * follow;
      focus.z += (Number(hovering) - focus.z) * follow;
      if (moving) {
        clock.time.value += dt;
        burst.z = Math.min(2, burst.z + dt);
        if (!drag) {
          yaw += velocity * dt;
          velocity *= Math.exp(-9 * dt);
        }
      } else velocity = 0;
      const t = clock.time.value;
      const parallax = moving && !drag ? focus.z * .078 : 0;
      scene.rotation.set(
        pitch + .029 * Math.sin(t * .59) - parallax * focus.y,
        yaw + .093 * Math.sin(t * .41) + parallax * focus.x,
        -.021 + .01 * Math.sin(t * .72), 'XYZ',
      );
      scene.position.y = .014 * Math.sin(t * .95);
      glow.render(scene, camera);
      dirty = false;
    }
    function invalidate() {
      dirty = true;
      if (!frame && loaded) frame = requestAnimationFrame(draw);
    }
    refresh.current = invalidate;
    function resize() {
      if (!canvas) return;
      const pixels = Math.min(1040, Math.round(canvas.clientWidth * Math.min(2, window.devicePixelRatio)));
      if (pixels < 1) return;
      renderer.setSize(pixels, pixels, false);
      glow.resize(pixels);
      clock.scale.value = pixels / 610;
      invalidate();
    }
    function reset() {
      yaw = START_YAW;
      pitch = START_PITCH;
      velocity = 0;
      if (!stopped.current && !reduced.matches) burst.set(0, 0, 0);
      invalidate();
    }
    function pointAt(event: PointerEvent) {
      if (!canvas || !event.isPrimary) return;
      const bounds = canvas.getBoundingClientRect();
      aim.set(
        2 * (event.clientX - bounds.left) / bounds.width - 1,
        1 - 2 * (event.clientY - bounds.top) / bounds.height,
      );
      hovering = true;
      invalidate();
    }
    function enter(event: PointerEvent) {
      if (!fine.matches || event.pointerType === 'touch') return;
      pointAt(event);
      if (!stopped.current && !reduced.matches) burst.set(aim.x, aim.y, 0);
    }
    function leave() {
      hovering = false;
      invalidate();
    }
    function onKey(event: KeyboardEvent) {
      switch (event.key) {
        case 'ArrowLeft': yaw -= .16; break;
        case 'ArrowRight': yaw += .16; break;
        case 'ArrowUp': pitch = tilt(pitch - .12); break;
        case 'ArrowDown': pitch = tilt(pitch + .12); break;
        case 'Home': reset(); break;
        default: return;
      }
      velocity = 0;
      event.preventDefault();
      invalidate();
    }
    function grab(event: PointerEvent) {
      if (!canvas || !event.isPrimary || event.button !== 0) return;
      canvas.setPointerCapture(event.pointerId);
      pointAt(event);
      if (!stopped.current && !reduced.matches) burst.set(aim.x, aim.y, 0);
      drag = { x: event.clientX, y: event.clientY, id: event.pointerId, t: event.timeStamp };
      velocity = 0;
    }
    function rotate(event: PointerEvent) {
      if (drag || (fine.matches && event.pointerType !== 'touch')) pointAt(event);
      if (!canvas || !drag || drag.id !== event.pointerId) return;
      const angle = (event.clientX - drag.x) * (Math.PI * 2 / canvas.clientWidth);
      yaw += angle;
      pitch = tilt(pitch + (event.clientY - drag.y) * 3.2 / canvas.clientHeight);
      velocity = THREE.MathUtils.clamp(angle * 1000 / Math.max(10, event.timeStamp - drag.t), -2, 2);
      drag = { x: event.clientX, y: event.clientY, id: event.pointerId, t: event.timeStamp };
      invalidate();
    }
    function drop(event: PointerEvent) {
      if (!drag || drag.id !== event.pointerId) return;
      if (event.timeStamp - drag.t > 65) velocity = 0;
      drag = null;
      if (event.pointerType === 'touch') leave();
    }
    const fail = () => { if (!disposed) setFailed(true); };
    const observer = new ResizeObserver(resize);
    observer.observe(canvas);
    canvas.addEventListener('webglcontextlost', fail);
    canvas.addEventListener('pointerenter', enter);
    canvas.addEventListener('pointerleave', leave);
    canvas.addEventListener('pointerdown', grab);
    canvas.addEventListener('pointermove', rotate);
    canvas.addEventListener('lostpointercapture', drop);
    canvas.addEventListener('dblclick', reset);
    canvas.addEventListener('keydown', onKey);
    reduced.addEventListener('change', invalidate);
    document.addEventListener('visibilitychange', invalidate);
    new GLTFLoader().loadAsync(MODEL).then(({ scene: model }) => {
      if (disposed) return release(model);
      const [cortex, cerebellum, stem] = ['Cortex', 'Cerebellum', 'Stem'].map((name) => model.getObjectByName(name));
      if (!(cortex instanceof THREE.Mesh && cerebellum instanceof THREE.Mesh && stem instanceof THREE.Mesh)) {
        release(model);
        return fail();
      }
      new Set([cortex.material, cerebellum.material, stem.material]).forEach((material) => material.dispose());
      scene.add(makeSculpture({
        Cortex: cortex.geometry, Cerebellum: cerebellum.geometry, Stem: stem.geometry,
      }, clock));
      loaded = true;
      resize();
      setReady(true);
    }).catch(fail);

    return () => {
      disposed = true;
      refresh.current = undefined;
      cancelAnimationFrame(frame);
      observer.disconnect();
      canvas.removeEventListener('webglcontextlost', fail);
      canvas.removeEventListener('pointerenter', enter);
      canvas.removeEventListener('pointerleave', leave);
      canvas.removeEventListener('pointerdown', grab);
      canvas.removeEventListener('pointermove', rotate);
      canvas.removeEventListener('lostpointercapture', drop);
      canvas.removeEventListener('dblclick', reset);
      canvas.removeEventListener('keydown', onKey);
      reduced.removeEventListener('change', invalidate);
      document.removeEventListener('visibilitychange', invalidate);
      release(scene);
      glow.dispose();
      renderer.dispose();
    };
  }, [failed]);

  if (failed) return (
    <img className="cortex-portrait" src="/api/cortex-artwork" draggable={false}
      alt="Static glass portrait. The 3D view is unavailable." />
  );
  return (
    <>
      {!ready && <span className="network-loading" role="status" aria-label="Loading brain" />}
      <canvas className="cortex-canvas" tabIndex={0} ref={host} role="img"
        aria-label="3D neural network. Drag or use arrow keys to rotate. Double-click or press Home to reset." />
    </>
  );
}
