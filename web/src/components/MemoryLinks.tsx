import { memo, useId } from 'react';
import type { MemoryNode } from '../types';
import type { ProjectedMarker } from './memoryMap';

type Link = { from: number; to: number; mutual: boolean };

// One strand per pair. Keep its direction so photons follow the note that
// contains the link, and send a second photon back for mutual references.
function strands(nodes: MemoryNode[]) {
  const indices = new Map(nodes.map((node, i) => [node.path, i]));
  const pairs = new Map<string, Link>();
  nodes.forEach((node, from) => {
    for (const path of node.links ?? []) {
      const to = indices.get(path);
      if (to === undefined || from === to) continue;
      const key = `${Math.min(from, to)}-${Math.max(from, to)}`;
      const pair = pairs.get(key);
      if (!pair) pairs.set(key, { from, to, mutual: false });
      else if (pair.from !== from) pair.mutual = true;
    }
  });
  return Array.from(pairs.values());
}

export const MemoryLinks = memo(function MemoryLinks({ nodes }: { nodes: MemoryNode[] }) {
  const id = useId();
  return (
    <svg className="memory-links" aria-hidden="true" viewBox="-500 -500 1000 1000" fill="none">
      <defs>
        <linearGradient id={id} gradientUnits="userSpaceOnUse" x1="-290" x2="290">
          <stop stopColor="var(--map-1)" />
          <stop offset=".36" stopColor="var(--map-2)" />
          <stop offset=".57" stopColor="var(--map-3)" />
          <stop offset=".8" stopColor="var(--map-4)" />
          <stop offset="1" stopColor="var(--map-5)" />
        </linearGradient>
      </defs>
      {strands(nodes).map(({ from, to, mutual }) => {
        const key = `${id}-${from}-${to}`;
        return (
          <g key={key} className="memory-link" data-from={from} data-to={to} stroke={`url(#${id})`}>
            <defs>
              <path id={key} pathLength="100" />
            </defs>
            <use href={`#${key}`} className="link-glow" />
            <use href={`#${key}`} className="link-line" />
            <use href={`#${key}`} className="link-pulse" />
            {mutual && <use href={`#${key}`} className="link-pulse link-return" />}
          </g>
        );
      })}
    </svg>
  );
});

// Capture references once per vault snapshot. The 3D render loop supplies
// the on-fiber coordinates in the same order as the buttons.
export function bindMemoryLinks(layer: HTMLElement) {
  const buttons = Array.from(layer.querySelectorAll('button'));
  const links = Array.from(layer.querySelectorAll<SVGGElement>('.memory-link'), (group) => ({
    group,
    path: group.querySelector('path')!,
    from: Number(group.dataset.from),
    to: Number(group.dataset.to),
  }));
  let positions: ProjectedMarker[] = [];
  let active = -1;
  let related: typeof links = [];

  // The pose holds still during a preview. Pick a clear side when focus
  // changes or the view resizes, without measuring labels on moving frames.
  function placeTitle() {
    const at = positions[active];
    if (!at) return;
    const title = buttons[active].querySelector('span')!;
    const map = layer.getBoundingClientRect();
    const viewport = layer.closest('.map-viewport')!.getBoundingClientRect();
    const r = map.width / 2;
    if (!r) return;
    const w = title.offsetWidth,
      h = title.offsetHeight;
    const x = map.left + (1 + at.x) * r,
      y = map.top + (1 - at.y) * r;
    const middle = Math.max(viewport.left + 10, Math.min(x - w / 2, viewport.right - 10 - w));
    const choices = [
      [middle, y - h - 22],
      [middle, y + 22],
      [x - w - 22, y - h / 2],
      [x + 22, y - h / 2],
    ];
    let best = Infinity;
    for (const [left, top] of choices) {
      if (
        left < viewport.left ||
        top < viewport.top ||
        left + w > viewport.right ||
        top + h > viewport.bottom
      )
        continue;
      let covered = 0;
      for (const { from, to } of related) {
        const other = positions[from === active ? to : from];
        const px = map.left + (1 + other.x) * r,
          py = map.top + (1 - other.y) * r;
        if (px > left - 8 && px < left + w + 8 && py > top - 8 && py < top + h + 8) covered++;
      }
      if (covered < best) {
        title.style.translate = `${left - x}px ${top - y}px`;
        best = covered;
      }
      if (best === 0) break;
    }
  }

  function highlight(button: HTMLButtonElement | null) {
    active = button ? buttons.indexOf(button) : -1;
    related = links.filter(({ from, to }) => active === from || active === to);
    layer.toggleAttribute('data-exploring', active >= 0);
    for (const node of buttons) node.removeAttribute('data-linked');
    for (const { group, from, to } of links) {
      const connected = active === from || active === to;
      group.toggleAttribute('data-active', connected);
      group.toggleAttribute(
        'data-match',
        buttons[from].hasAttribute('data-match') && buttons[to].hasAttribute('data-match'),
      );
      if (connected) buttons[active === from ? to : from].setAttribute('data-linked', '');
    }
    placeTitle();
  }

  function draw(points: ProjectedMarker[]) {
    positions = points;
    for (const { path, group, from, to } of links) {
      if (!group.hasAttribute('data-active') && !group.hasAttribute('data-match')) {
        if (path.hasAttribute('d')) path.removeAttribute('d');
        continue;
      }
      // Two separate subpaths keep directional pulses on the source and
      // target fibers even when the notes are on opposite sides of the map.
      path.setAttribute('d', points[from].outgoing + points[to].incoming);
    }
    placeTitle();
  }
  return { highlight, draw, placeTitle };
}
