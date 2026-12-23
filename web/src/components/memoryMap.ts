import { Vector3 } from 'three';
import type { Region, Thread } from './cortexMaterials';
import { stroke } from './cortexGlow';

type Site = {
  thread: Thread;
  index: number;
  tip: Vector3;
  gap: number;
};
export type ProjectedMarker = { x: number; y: number; outgoing: string; incoming: string };
type Branch = Site & {
  home: Site;
  button: HTMLButtonElement;
  screen: Vector3;
  marker: ProjectedMarker;
  progress: number;
  source: boolean;
  slot: number;
};
export type Project = (p: Vector3, out: Vector3) => Vector3;

// Choose roots directly on the anatomical fibers. Reserve the distal forks
// for originals. The other nerves and the cord also carry ordinary notes.
function attachmentSites(threads: Thread[]) {
  const pools: Record<Region | 'source', Site[]> = { brain: [], spine: [], nerve: [], source: [] };
  for (const thread of threads) {
    const { region, points } = thread;
    const stride = Math.max(1, Math.floor(points.length / 12));
    for (let i = 2; i < points.length - 2; i += stride) {
      const tip = points[i];
      // Inset the cortical sites from the silhouette. Keep the cord and
      // nerve anchors on the actual braid, including during a spring drag.
      if (region === 'brain') {
        const cortex = ((tip.x + 32) / 164) ** 2 + ((tip.y + 287) / 105) ** 2;
        const cerebellum = ((tip.x - 49) / 48) ** 2 + ((tip.y + 165) / 30) ** 2;
        if (Math.min(cortex, cerebellum) > 1) continue;
      }
      if (region === 'spine' && (tip.y < -122 || tip.y > 390)) continue;
      if (region === 'nerve' && (Math.abs(tip.x - 41) < 51 || tip.y > 383)) continue;
      if (Math.abs(tip.x) > 265) continue;
      const pool = region === 'nerve' && i > points.length * 0.67 ? 'source' : region;
      const seedX = { brain: -138, spine: 21, nerve: -110, source: 151 }[pool];
      const seedY = { brain: -290, spine: 72, nerve: 212, source: 202 }[pool];
      pools[pool].push({ thread, index: i, tip, gap: 1e7 / (1 + Math.hypot(tip.x - seedX, tip.y - seedY)) });
    }
  }
  const order: Region[] = [
    'brain',
    'nerve',
    'spine',
    'brain',
    'brain',
    'nerve',
    'brain',
    'brain',
    'brain',
    'nerve',
    'brain',
    'spine',
    'brain',
    'brain',
    'nerve',
  ];
  const slots: Site[][] = [[], []];
  function choose(slot: number, source: boolean) {
    const series = slots[Number(source)];
    if (series[slot]) return series[slot];
    const region = source ? 'source' : order[slot % order.length];
    const pool = pools[region];
    const score = (s: Site) => s.gap * (1 + s.tip.z / 380);
    const best = pool.reduce((a, b) => (score(a) > score(b) ? a : b));
    const tip = best.tip;
    // Space markers by selecting an unused point on a fiber. Moving a
    // projected button in screen space would detach it from that fiber.
    const neighbors = region === 'nerve' || region === 'source' ? [pools.nerve, pools.source] : [pool];
    for (const group of neighbors) {
      for (const site of group) {
        const p = site.tip;
        const dz = p.z - tip.z;
        const dx = p.x - tip.x - 0.06 * dz;
        const dy = p.y - tip.y - (region === 'brain' ? 0.05 * dz : 0);
        site.gap = Math.min(site.gap, dx * dx + dy * dy + 0.001 * dz * dz);
      }
    }
    if (pool.every((site) => site.gap === 0))
      pool.forEach((site) => {
        site.gap = 1;
      });
    series.push(best);
    return best;
  }
  // Pick another sample on the same anatomical region, never a point between fibers.
  function group(branches: Branch[]) {
    const leaders = new Map<string, Site>();
    // Spread group anchors across the anatomy, even with regularly spaced groups.
    for (const { button, home } of branches) {
      const id = button.dataset.cluster;
      if (!id) continue;
      const preferred = order[(Number(id) - 1) % order.length];
      if (!leaders.has(id) || home.thread.region === preferred) leaders.set(id, home);
    }
    const occupied = new Set<Site>();
    const gaps = new Map<Site, number>();
    for (const branch of branches) {
      const id = branch.button.dataset.cluster;
      const anchor = id && leaders.get(id);
      let site = branch.home;
      if (anchor && anchor !== branch.home) {
        const pool = pools[anchor.thread.region];
        let best = Infinity;
        for (const candidate of pool) {
          if (occupied.has(candidate)) continue;
          const separation = Math.min(candidate.gap, gaps.get(candidate) ?? Infinity);
          if (!separation) continue;
          const cost = anchor.tip.distanceToSquared(candidate.tip) + 450000 / (1 + separation);
          if (cost < best) {
            best = cost;
            site = candidate;
          }
        }
        occupied.add(site);
        for (const candidate of pool) {
          const dx = candidate.tip.x - site.tip.x,
            dy = candidate.tip.y - site.tip.y;
          gaps.set(candidate, Math.min(gaps.get(candidate) ?? Infinity, dx * dx + dy * dy));
        }
      }
      Object.assign(branch, site);
      branch.button.dataset.region = site.thread.region;
    }
  }
  return { choose, group };
}

export function createMemoryMap(layer: HTMLElement, threads: Thread[]) {
  const { choose, group } = attachmentSites(threads);
  const live = new Map<HTMLButtonElement, Branch>();
  let initial = true;
  let branches: Branch[] = [],
    points: ProjectedMarker[] = [];
  const sample = new Vector3();
  const active = new Set<Thread>();
  function illuminate() {
    active.clear();
    for (const { button, thread } of branches) {
      if (button.matches('[data-preview], [data-linked], [data-match], [data-peer]')) active.add(thread);
    }
  }
  function sync() {
    const used = [new Set<number>(), new Set<number>()];
    const next = [0, 0];
    for (const [button, { slot, source }] of live) {
      if (button.parentElement !== layer) live.delete(button);
      else used[Number(source)].add(slot);
    }
    branches = Array.from(layer.querySelectorAll('button'), (button) => {
      const existing = live.get(button);
      if (existing) return existing;
      const source = button.hasAttribute('data-thread');
      const region = Number(source);
      while (used[region].has(next[region])) next[region]++;
      const slot = next[region]++;
      const site = choose(slot, source);
      button.dataset.region = site.thread.region;
      button.style.setProperty('--offset', `-${(slot * 1.37) % 3}s`);
      const marker = { x: 0, y: 0, outgoing: '', incoming: '' };
      const branch = {
        ...site,
        home: site,
        button,
        slot,
        source,
        marker,
        screen: new Vector3(),
        progress: initial ? 1 : 0,
      };
      live.set(button, branch);
      return branch;
    });
    group(branches);
    points = branches.map((branch) => branch.marker);
    initial = false;
    illuminate();
  }

  function draw(
    ctx: CanvasRenderingContext2D,
    project: Project,
    size: number,
    colors: string[],
    dt: number,
    moving: boolean,
    held?: Branch,
  ) {
    const half = size / 2;
    for (const branch of branches) {
      branch.progress = moving ? Math.min(1, branch.progress + dt / 0.5) : 1;
      const { progress, tip, screen, marker, thread, index, button, source } = branch;
      project(tip, screen);
      const x = screen.x,
        y = screen.y;
      const cluster = button.dataset.cluster;
      const color = colors[cluster ? (Number(cluster) - 1) % colors.length : source ? 4 : thread.color];
      if (button.style.getPropertyValue('--light') !== color) button.style.setProperty('--light', color);
      button.style.transform = `translate3d(${x.toFixed(2)}px, ${y.toFixed(2)}px, 0) scale(var(--inverse))`;
      button.style.zIndex = String(branch === held ? 950 : Math.round(400 + screen.z));
      button.toggleAttribute('data-far', screen.z < -20);
      if (progress < 1) button.style.opacity = String(progress);
      else if (button.style.opacity) button.style.removeProperty('opacity');
      marker.x = x / half;
      marker.y = -y / half;
      marker.incoming = marker.outgoing = '';
      if (progress >= 1 && !active.has(thread)) continue;

      // Grow and pulse along the exact polyline sampled by the renderer.
      // Use the longer side of the site so the trace stays inside its fiber.
      const direction = index > (thread.points.length - 1) / 2 ? -1 : 1;
      const span = Math.min(7, direction < 0 ? index : thread.points.length - 1 - index);
      const segment: string[] = [];
      if (progress < 1) ctx.beginPath();
      for (let i = span; i >= 0; i--) {
        project(thread.points[index + i * direction], sample);
        if (progress < 1 && span - i <= progress * span) ctx.lineTo(sample.x, sample.y);
        if (active.has(thread)) segment.push(`${(sample.x * 500) / half},${(sample.y * 500) / half}`);
      }
      if (progress < 1) stroke(ctx, color, 1.2, 1 - progress * progress);
      if (segment.length) {
        marker.incoming = 'M' + segment.join('L');
        marker.outgoing = 'M' + segment.reverse().join('L');
      }
    }
    return points;
  }
  sync();
  return { sync, live, draw, active, illuminate };
}
