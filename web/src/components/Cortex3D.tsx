import { useEffect, useLayoutEffect, useRef, useState, type CSSProperties } from 'react';
import { Minus, Plus, Scan } from 'lucide-react';
import * as THREE from 'three';
import { GLTFLoader } from 'three/examples/jsm/loaders/GLTFLoader.js';
import type { MemoryNode } from '../types';
import { createGlow } from './cortexGlow';
import { makeSculpture, signalState } from './cortexMaterials';
import { bindMemoryLinks, MemoryLinks } from './MemoryLinks';
import { createMemoryMap } from './memoryMap';
import { OrbitHud } from './OrbitHud';
import { useMapZoom } from './useMapZoom';

const MODEL = new URL('../assets/aion.glb', import.meta.url).href;
const START_YAW = .115;
const START_PITCH = .105;
const tilt = (angle: number) => THREE.MathUtils.clamp(angle, -.88, .94);

// On the WebGL fallback, distribute the same buttons over the portrait.
function portraitPoint(i: number, count: number) {
  const radius = Math.sqrt((i + .5) / count);
  return { x: .6 * radius * Math.cos(i * 2.4), y: .36 - .44 * radius * Math.sin(i * 2.4) };
}

function portraitPosition(i: number, count: number) {
  const { x, y } = portraitPoint(i, count);
  return { transform: `translate(${x * 50}cqw, ${-y * 50}cqh) scale(var(--inverse))` };
}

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

interface CortexProps {
  paused: boolean;
  nodes: MemoryNode[];
  target: string | null;
  onLocated: () => void;
  onOpenNote: (path: string) => void;
}

export function Cortex3D({ paused, nodes, target, onLocated, onOpenNote }: CortexProps) {
  const host = useRef<HTMLCanvasElement>(null);
  const { viewport, art, view, zoom, zoomBy, center, pan, reset: resetZoom } = useMapZoom();
  const resetPose = useRef<() => void>();
  const panning = useRef<{ id: number; x: number; y: number } | null>(null);
  const layer = useRef<HTMLDivElement>(null);
  const map = useRef<ReturnType<typeof createMemoryMap>>();
  const links = useRef<ReturnType<typeof bindMemoryLinks>>();
  const moved = useRef(false);
  const preview = useRef<HTMLButtonElement | null>(null);
  const stopped = useRef(paused);
  const refresh = useRef<() => void>();
  const [failed, setFailed] = useState(false);
  const [ready, setReady] = useState(false);
  // Keep total marker area roughly constant beyond the first dozen notes.
  const density = Math.sqrt(12 / Math.max(12, nodes.length));
  const detail = Math.min(1, Math.max(.31, density) * Math.sqrt(zoom));

  // Only one label may be active, even when keyboard focus and the pointer
  // are on different memories. A pointer drag must dismiss the label too.
  function showTitle(button: HTMLButtonElement | null) {
    if (preview.current === button) return;
    preview.current?.removeAttribute('data-preview');
    preview.current = button;
    button?.setAttribute('data-preview', '');
    links.current?.highlight(button);
  }

  useLayoutEffect(() => {
    if (!layer.current) return;
    if (!preview.current?.isConnected) preview.current = null;
    links.current = bindMemoryLinks(layer.current);
    links.current.highlight(preview.current);
    if (failed) links.current.draw(nodes.map((_, i) => portraitPoint(i, nodes.length)));
    map.current?.sync();
    refresh.current?.();
  }, [nodes, failed]);

  useLayoutEffect(() => {
    if (!target || (!ready && !failed)) return;
    const index = nodes.findIndex(node => node.path === target);
    const button = layer.current?.querySelectorAll('button')[index];
    if (button) {
      center(button, Math.max(2.5, view.current.scale));
      button.focus({ preventScroll: true });
      showTitle(button);
    }
    onLocated();
  }, [target, ready, failed, nodes, onLocated]);

  useLayoutEffect(() => {
    links.current?.placeTitle();
  }, [zoom]);

  function resetMap() {
    showTitle(null);
    resetZoom();
    resetPose.current?.();
  }

  useEffect(() => {
    stopped.current = paused;
    refresh.current?.();
  }, [paused]);

  useEffect(() => {
    const canvas = host.current;
    const surface = art.current;
    const markers = layer.current;
    if (!canvas || !surface || !markers || failed) return;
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
    let frame = 0, last = 0, width = 0, poseTime = 0;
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
        if (!drag && !preview.current && view.current.scale === 1) {
          poseTime += dt;
          yaw += velocity * dt;
          velocity *= Math.exp(-9 * dt);
        } else if (!drag) velocity = 0;
      } else velocity = 0;
      const t = poseTime;
      const parallax = moving && !drag ? focus.z * .078 : 0;
      if (!preview.current && view.current.scale === 1) {
        scene.rotation.set(
          pitch + .029 * Math.sin(t * .59) - parallax * focus.y,
          yaw + .093 * Math.sin(t * .41) + parallax * focus.x,
          -.021 + .01 * Math.sin(t * .72), 'XYZ',
        );
      }
      scene.position.y = .014 * Math.sin(t * .95);
      glow.render(scene, camera);
      projectNodes();
      dirty = false;
    }
    function projectNodes() {
      const points = map.current?.project(width);
      if (points) links.current?.draw(points);
    }
    function invalidate() {
      dirty = true;
      if (!frame && loaded) frame = requestAnimationFrame(draw);
    }
    refresh.current = invalidate;
    function resize() {
      if (!canvas) return;
      width = canvas.clientWidth;
      const pixels = Math.min(1040, Math.round(width * Math.min(2, window.devicePixelRatio)));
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
    resetPose.current = reset;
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
      if (view.current.scale > 1) {
        switch (event.key) {
          case 'ArrowLeft': pan(40, 0); break;
          case 'ArrowRight': pan(-40, 0); break;
          case 'ArrowUp': pan(0, 40); break;
          case 'ArrowDown': pan(0, -40); break;
          default: return;
        }
        event.preventDefault();
        showTitle(null);
        return;
      }
      switch (event.key) {
        case 'ArrowLeft': yaw -= .16; break;
        case 'ArrowRight': yaw += .16; break;
        case 'ArrowUp': pitch = tilt(pitch - .12); break;
        case 'ArrowDown': pitch = tilt(pitch + .12); break;
        default: return;
      }
      showTitle(null);
      velocity = 0;
      event.preventDefault();
      invalidate();
    }
    function grab(event: PointerEvent) {
      if (!event.isPrimary || event.button !== 0 || !(event.target instanceof Element)) return;
      moved.current = false;
      event.target.setPointerCapture(event.pointerId);
      pointAt(event);
      if (!stopped.current && !reduced.matches) burst.set(aim.x, aim.y, 0);
      drag = { x: event.clientX, y: event.clientY, id: event.pointerId, t: event.timeStamp };
      velocity = 0;
    }
    function rotate(event: PointerEvent) {
      if (drag || (fine.matches && event.pointerType !== 'touch')) pointAt(event);
      if (!canvas || !drag || drag.id !== event.pointerId) return;
      if (!moved.current) {
        if (Math.hypot(event.clientX - drag.x, event.clientY - drag.y) < 6) return;
        moved.current = true;
        showTitle(null);
        surface?.setAttribute('data-dragging', '');
      }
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
      surface?.removeAttribute('data-dragging');
      if (event.pointerType === 'touch') leave();
    }
    const fail = () => { if (!disposed) setFailed(true); };
    const observer = new ResizeObserver(resize);
    observer.observe(canvas);
    canvas.addEventListener('webglcontextlost', fail);
    surface.addEventListener('pointerenter', enter);
    surface.addEventListener('pointerleave', leave);
    surface.addEventListener('pointerdown', grab);
    surface.addEventListener('pointermove', rotate);
    surface.addEventListener('lostpointercapture', drop);
    surface.addEventListener('pointerup', drop);
    surface.addEventListener('pointercancel', drop);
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
      const { group, junctions } = makeSculpture({
        Cortex: cortex.geometry, Cerebellum: cerebellum.geometry, Stem: stem.geometry,
      }, clock);
      scene.add(group);
      scene.rotation.set(START_PITCH, START_YAW, -.021);
      scene.updateMatrixWorld();
      camera.updateMatrixWorld();
      map.current = createMemoryMap(markers, junctions, cortex.geometry, scene, camera);
      loaded = true;
      resize();
      projectNodes();
      setReady(true);
    }).catch(fail);

    return () => {
      disposed = true;
      map.current = undefined;
      refresh.current = undefined;
      cancelAnimationFrame(frame);
      observer.disconnect();
      canvas.removeEventListener('webglcontextlost', fail);
      surface.removeEventListener('pointerenter', enter);
      surface.removeEventListener('pointerleave', leave);
      surface.removeEventListener('pointerdown', grab);
      surface.removeEventListener('pointermove', rotate);
      surface.removeEventListener('lostpointercapture', drop);
      surface.removeEventListener('pointerup', drop);
      surface.removeEventListener('pointercancel', drop);
      resetPose.current = undefined;
      canvas.removeEventListener('keydown', onKey);
      reduced.removeEventListener('change', invalidate);
      document.removeEventListener('visibilitychange', invalidate);
      release(scene);
      glow.dispose();
      renderer.dispose();
    };
  }, [failed]);

  return (
    <>
      <div ref={viewport} className="map-viewport" data-zoomed={zoom > 1}
        onDoubleClick={(event) => {
          if (!(event.target as Element).closest('button')) resetMap();
        }}
        onKeyDownCapture={(event) => {
          if (event.ctrlKey || event.metaKey || event.altKey) return;
          switch (event.key) {
            case '+': case '=': zoomBy(1.25); break;
            case '-': zoomBy(.8); break;
            case 'Home': case '0': resetMap(); break;
            default: return;
          }
          event.preventDefault();
        }}
        onPointerDownCapture={(event) => {
          if (!event.isPrimary || event.button !== 0) return;
          moved.current = false;
          if (view.current.scale === 1) return;
          event.stopPropagation();
          (event.target as Element).setPointerCapture(event.pointerId);
          panning.current = { id: event.pointerId, x: event.clientX, y: event.clientY };
        }}
        onPointerMoveCapture={(event) => {
          const drag = panning.current;
          if (!drag || drag.id !== event.pointerId) return;
          event.stopPropagation();
          const dx = event.clientX - drag.x, dy = event.clientY - drag.y;
          if (!moved.current && Math.hypot(dx, dy) < 5) return;
          moved.current = true;
          showTitle(null);
          pan(dx, dy);
          drag.x = event.clientX;
          drag.y = event.clientY;
        }}
        onLostPointerCapture={() => { panning.current = null; }}
      >
        <div className="cortex-art">
          <OrbitHud />
          <div ref={art} className="cortex-interaction">
            {failed ? (
              <img className="cortex-portrait" src="/api/cortex-artwork" draggable={false}
                alt="Static glass portrait. The 3D view is unavailable." />
            ) : (
              <>
                {!ready && <span className="network-loading" role="status" aria-label="Loading brain" />}
                <canvas className="cortex-canvas" tabIndex={0} ref={host} role="img"
                  aria-label="3D neural network. Drag to rotate, or pan when zoomed. Scroll or use plus and minus to zoom. Home resets the view. Tab to explore memories." />
              </>
            )}
            <div ref={layer} key={failed ? 'portrait' : 'model'} className="memory-layer"
              role="group" aria-label="Memory nodes"
              hidden={!ready && !failed} data-paused={paused}
              style={{ '--detail': detail } as CSSProperties}>
              <MemoryLinks nodes={nodes} />
              {nodes.map(({ path, title }, i) => (
                <button key={path} type="button" className="memory-node" aria-label={title}
                  aria-haspopup="dialog"
                  style={failed ? portraitPosition(i, nodes.length) : undefined}
                  onPointerEnter={(e) => {
                    if (!e.buttons && e.pointerType !== 'touch') showTitle(e.currentTarget);
                  }}
                  onPointerLeave={(e) => {
                    if (preview.current === e.currentTarget) showTitle(null);
                  }}
                  onFocus={(e) => {
                    if (!e.currentTarget.matches(':focus-visible')) return;
                    if (view.current.scale > 1) center(e.currentTarget);
                    showTitle(e.currentTarget);
                  }}
                  onBlur={(e) => {
                    if (preview.current === e.currentTarget) showTitle(null);
                  }}
                  onKeyDown={(e) => {
                    if (e.key === 'Escape') showTitle(null);
                  }}
                  onClick={(event) => {
                    showTitle(null);
                    if (!moved.current || !event.detail) onOpenNote(path);
                  }}>
                  <span className="memory-title" aria-hidden="true">{title}</span>
                </button>
              ))}
            </div>
          </div>
        </div>
      </div>
      <div className="map-controls" role="group" aria-label="Map zoom">
        <button type="button" aria-label="Zoom out" title="Zoom out (−)" disabled={zoom <= 1}
          onClick={() => zoomBy(.8)}><Minus size={16} /></button>
        <button type="button" aria-label="Reset map" title="Reset map (Home)" onClick={resetMap}>
          <Scan size={15} />{Math.round(zoom * 100)}%
        </button>
        <button type="button" aria-label="Zoom in" title="Zoom in (+)" disabled={zoom >= 4}
          onClick={() => zoomBy(1.25)}><Plus size={16} /></button>
      </div>
    </>
  );
}
