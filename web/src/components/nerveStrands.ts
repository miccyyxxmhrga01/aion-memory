import { Vector3 } from 'three';
import type { AddThread } from './cortexMaterials';

// These offshoots belong to the anatomy. They share a nerve's 3D path at
// the fork and never enter the pool of sites used to place memories.
export function peripheralFibers(points: Vector3[]) {
  const last = points.length - 1;
  const start = points[0];
  const end = points[last];
  const side = Math.sign(end.x - start.x);
  const length = start.distanceTo(end);
  const reach = Math.min(68, length * 0.36);
  const seed = start.y * 0.13 + end.z * 0.09;
  const trunk = length > 150;
  const count = trunk ? 32 : 13;
  const rise = Math.min(reach * 0.65, Math.max(0, end.y + 54));
  const drop = Math.min(reach * 1.3, 398 - end.y);
  const steps = Math.max(6, Math.ceil(last / 3));
  return Array.from({ length: count }, (_, j) => {
    const phase = seed + j * 2.399963;
    const inner = trunk && j % 3 === 0;
    const fork = inner ? 0 : Math.floor(last * (j % 5) * (trunk ? 0.04 : 0.09));
    const outward = 0.38 * Math.sin(phase) - 0.12;
    const descent = (drop + rise) * (0.5 + 0.5 * Math.cos(phase)) - rise;
    const depth = Math.sin(phase * 1.7) * reach;
    return Array.from({ length: steps + 1 }, (_, k) => {
      const t = k / steps;
      const p = points[fork + Math.round((last - fork) * t)];
      const arc = Math.sin(t * Math.PI) * reach;
      const turn = phase + t * (3 + (j % 4));
      const inward = inner ? (0.76 - 0.38 * t) * (p.x - start.x) : 0;
      return new Vector3(
        p.x - inward + side * (t * reach * outward + 0.23 * arc * Math.sin(turn)),
        p.y + t * descent + 0.18 * arc * Math.cos(turn),
        p.z + t * depth + 0.42 * arc * Math.sin(turn * 0.8),
      );
    });
  });
}

// The medulla narrows into a bundle. Its outer fibers bow out above the
// tapered end. The nerve roots leave actual points on the bundle.
export function addRoots(add: AddThread) {
  function cord(t: number, phase: number) {
    const radius = 42 * (1 - t) ** 5 + 19 * Math.sin(Math.PI * t ** 1.65) ** 2;
    const turn = phase + t * 5.5 + 0.33 * Math.sin(12 * t + phase);
    return new Vector3(
      317 + t * 62 + 44 * Math.sin(Math.PI * t ** 1.65) + radius * Math.cos(turn),
      228 + 668 * t + 9 * t ** 12 * Math.cos(phase),
      30 * Math.sin(t * 6) + radius * Math.sin(turn),
    );
  }
  const stops = [0, 4, 7, 13, 18, 26, 36];
  const colors = [5, 0, 1, 2, 3, 7];
  for (let j = 0; j < 12; j++) {
    const phase = (j * Math.PI * 2) / 12;
    colors.forEach((color, k) => {
      const path = Array.from({ length: stops[k + 1] - stops[k] + 1 }, (_, i) =>
        cord((stops[k] + i) / 36, phase),
      );
      const shade = j % 4 === 0 ? colors[Math.max(0, k - 1)] : color;
      const weight = (j % 2 ? 0.77 : 1) * (k === 5 ? 0.58 : 1);
      add('spine', k > 0 && j % 4 === 1 ? 4 : shade, weight, path);
    });
  }

  // Fine peripheral branches at the neck split away from the main braid.
  for (const side of [-1, 1]) {
    const origin = cord((side > 0 ? 8 : 7) / 36, side > 0 ? 0 : Math.PI);
    const branch = (x: number, y: number, z: number) =>
      new Vector3(origin.x + x * side, origin.y + y + 0.08 * x * side, origin.z + z * side);
    const fork = branch(109, 26, 40);
    const tip = branch(171, 21, 8);
    add('nerve', 2, 1, [origin, branch(51, 21, 10), fork, tip, branch(206, 27, -14), branch(233, 7, -38)]);
    add('nerve', 4, 0.9, [fork, branch(145, 48, 59), branch(183, 71, 50)]);
    add('nerve', 2, 0.9, [tip, branch(206, 36, 2), branch(248, 63, 25)]);
  }
  for (let i = 0; i < 11; i++) {
    const t = (9 + 2 * i) / 36;
    for (const side of [-1, 1]) {
      const phase = side < 0 ? Math.PI : 0;
      const origin = cord(t, phase);
      const reach = (78 + 150 * Math.sin((Math.PI * (i + 1)) / 12)) * (side > 0 ? 0.78 : 1);
      const depth = 142 * Math.sin(i * 2.4 + side);
      const drop = Math.min(873 - origin.y, 96 + 92 * Math.sin((Math.PI * i) / 11) + 19 * side);
      const p = (x: number, y: number, z = 0) =>
        new Vector3(origin.x + side * x * reach, origin.y + y * drop, origin.z + depth * x + z);
      const joint = p(0.34, 0.22, 12);
      const split = p(0.72, 0.49, -11);
      const color = i < 2 ? 2 : i < 5 ? 3 : 7;
      const bend = 0.052 * Math.sin(5 * i + side);
      add('nerve', color, 0.78, [
        origin,
        p(0.15, 0.13),
        joint,
        p(0.53, 0.37 + bend),
        split,
        p(0.9, 0.68),
        p(0.96 + bend, 0.84),
        p(1, 1),
      ]);
      add('nerve', color, 0.52, [joint, p(0.51, 0.43, 35), p(0.54 + bend, 0.67, 66), p(0.71, 0.93, 93)]);
      if (i % 2 === 1) add('nerve', color, 0.48, [split, p(0.88, 0.56, -39), p(1.13, 0.81, -78)]);
    }
  }
}
