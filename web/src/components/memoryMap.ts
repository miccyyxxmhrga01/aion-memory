import * as THREE from 'three';

// Spread the first few memories across the initial view, then fill its gaps.
// Use model coordinates so the memory points rotate with the cortex.
function spreadJunctions(points: THREE.Vector3[], view: THREE.Matrix4) {
  const pool = points.map((point) => {
    const screen = point.clone().applyMatrix4(view);
    // Prefer the interior of the projected cortex to the thin, bright rim.
    const r2 = (screen.x / .76) ** 2 + ((screen.y - .21) / .5) ** 2;
    const weight = (1 + .22 * point.z) / (1 + 6 * r2 ** 6);
    return { point, screen, weight, distance: Infinity };
  });
  const ordered: THREE.Vector3[] = [];
  const seed = new THREE.Vector2(-.32, .2);
  let next = pool.reduce((best, item) => (
    seed.distanceToSquared(item.screen) < seed.distanceToSquared(best.screen) ? item : best
  ));
  while (pool.length) {
    const { screen } = next;
    ordered.push(next.point);
    pool.splice(pool.indexOf(next), 1);
    let high = -1;
    for (const item of pool) {
      const distance = (screen.x - item.screen.x) ** 2 + (screen.y - item.screen.y) ** 2;
      item.distance = Math.min(item.distance, distance);
      const score = item.distance * item.weight;
      if (score > high) {
        next = item;
        high = score;
      }
    }
  }
  return ordered;
}

type Marker = { button: HTMLButtonElement; anchor: THREE.Vector3; screen: THREE.Vector3 };

// Two points on opposite sides of the glass can project to the very same
// pixel. Nudge only their screen positions, leaving the 3D anchors untouched.
function separate(markers: Marker[], gap: number) {
  for (let pass = 0; pass < 3; pass++) {
    markers.sort((a, b) => a.screen.x - b.screen.x);
    let adjusted = false;
    for (let i = 0; i < markers.length; i++) {
      const a = markers[i].screen;
      for (let j = i + 1; j < markers.length; j++) {
        const b = markers[j].screen;
        const dx = b.x - a.x, dy = b.y - a.y;
        if (dx >= gap) break;
        if (Math.abs(dy) >= gap) continue;
        const distance = Math.hypot(dx, dy);
        if (distance >= gap * .998) continue;
        const shift = (gap - distance) * .5;
        const x = distance ? dx * shift / distance : shift;
        const y = distance ? dy * shift / distance : 0;
        a.x -= x;
        a.y -= y;
        b.x += x;
        b.y += y;
        adjusted = true;
      }
    }
    if (!adjusted) break;
  }
}

export function createMemoryMap(
  layer: HTMLElement,
  junctions: THREE.Vector3[],
  cortex: THREE.BufferGeometry,
  scene: THREE.Scene,
  camera: THREE.Camera,
) {
  const matrix = new THREE.Matrix4();
  function projection() {
    return matrix.multiplyMatrices(camera.projectionMatrix, camera.matrixWorldInverse)
      .multiply(scene.matrixWorld);
  }
  const anchors = spreadJunctions(junctions, projection());
  const vertices = cortex.getAttribute('position');
  const slots = new Map<HTMLButtonElement, number>();
  let markers: Marker[] = [];
  let points: THREE.Vector3[] = [];
  let previousSize = 0;
  const previousView = new THREE.Matrix4();

  function sync() {
    // React keys buttons by vault path. Preserve those slots across live edits,
    // insertions and deletions, reusing any holes before extending the map.
    for (const button of slots.keys()) {
      if (button.parentNode !== layer) slots.delete(button);
    }
    const used = new Set(slots.values());
    let free = 0;
    const buttons = Array.from(layer.querySelectorAll('button'));
    for (const button of buttons) {
      if (slots.has(button)) continue;
      while (used.has(free)) free++;
      const slot = free++;
      slots.set(button, slot);
      // Larger vaults can use the rest of the cortex surface too.
      if (slot >= anchors.length) {
        const index = Math.floor(((slot * .61803398875) % 1) * vertices.count);
        anchors.push(new THREE.Vector3().fromBufferAttribute(vertices, index));
      }
      const { x, y } = anchors[slot];
      const tint = x - .33 * y;
      const color = tint < -.42 ? '#36eaff' : tint < -.12 ? '#539cff'
        : tint < .14 ? '#bc80ff' : tint < .33 ? '#ff7fc8' : '#ffae52';
      button.style.setProperty('--light', color);
      button.style.setProperty('--offset', `-${(slot * 1.37) % 3}s`);
    }
    markers = buttons.map((button) => ({
      button, anchor: anchors[slots.get(button)!], screen: new THREE.Vector3(),
    }));
    // separate() sorts markers along the X axis. Preserve node order for links.
    points = markers.map(({ screen }) => screen);
    previousSize = -1;
  }

  const centerDepth = new THREE.Vector3().project(camera).z;
  function project(size: number) {
    // Reuse the exact camera and model matrices used by the last WebGL draw.
    // No layout reads or React state updates in the animation loop.
    const transform = projection();
    if (size === previousSize && previousView.equals(transform)) return;
    previousSize = size;
    previousView.copy(transform);
    for (const { anchor, screen } of markers) screen.copy(anchor).applyMatrix4(transform);
    const gap = THREE.MathUtils.clamp(size * .048, 22, 32);
    if (size > 0 && markers.length > 1) {
      separate(markers, Math.min(2 * gap / size, .72 / Math.sqrt(markers.length)));
    }
    for (const { button, screen: p } of markers) {
      const dx = (p.x * size / 2).toFixed(2);
      const dy = (-p.y * size / 2).toFixed(2);
      button.style.transform = `translate3d(${dx}px, ${dy}px, 0) scale(var(--inverse))`;
      button.style.zIndex = String(Math.round((1 - p.z) * 10000));
      button.toggleAttribute('data-far', p.z > centerDepth);
    }
    return points;
  }
  sync();
  return { sync, project };
}
