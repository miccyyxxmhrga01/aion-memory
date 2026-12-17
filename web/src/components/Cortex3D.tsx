import { useEffect, useRef, useState } from 'react';
import * as THREE from 'three';
import type { LobeId } from '../types';

export interface Cortex3DProps {
  activeLobe: LobeId;
  paused: boolean;
  onSelectLobe?: (lobe: LobeId) => void;
}

const MAX_TILT_X = (55 * Math.PI) / 180;
const INITIAL_ORBIT_X = 0.08;
const INITIAL_ORBIT_Y = -0.86;

const PALETTE = {
  cyan: new THREE.Color('#5ef2ff'),
  blue: new THREE.Color('#3da9ff'),
  violet: new THREE.Color('#b975ff'),
  magenta: new THREE.Color('#ff5eb8'),
  gold: new THREE.Color('#ff9e44'),
} as const;

const LOBE_WAVE_COLORS: Record<1 | 2 | 3 | 4, THREE.Color> = {
  1: PALETTE.cyan,
  2: PALETTE.blue,
  3: PALETTE.violet,
  4: PALETTE.gold,
};

// ============================================================================
// 1. Deterministic 3D Noise & PRNG Helpers
// ============================================================================

const PERM = new Uint8Array(512);
(() => {
  const p = new Uint8Array(256);
  for (let i = 0; i < 256; i++) p[i] = i;
  let seed = 0x5a17c391;
  for (let i = 255; i > 0; i--) {
    seed = (Math.imul(seed, 1664525) + 1013904223) >>> 0;
    const j = seed % (i + 1);
    const tmp = p[i];
    p[i] = p[j];
    p[j] = tmp;
  }
  for (let i = 0; i < 512; i++) {
    PERM[i] = p[i & 255];
  }
})();

function fade(t: number): number {
  return t * t * t * (t * (t * 6 - 15) + 10);
}

function lerp(a: number, b: number, t: number): number {
  return a + t * (b - a);
}

function smoothstep(edge0: number, edge1: number, x: number): number {
  const t = Math.max(0, Math.min(1, (x - edge0) / (edge1 - edge0)));
  return t * t * (3 - 2 * t);
}

function clamp01(v: number): number {
  return v < 0 ? 0 : v > 1 ? 1 : v;
}

function grad3(hash: number, x: number, y: number, z: number): number {
  const h = hash & 15;
  const u = h < 8 ? x : y;
  const v = h < 4 ? y : h === 12 || h === 14 ? x : z;
  return ((h & 1) === 0 ? u : -u) + ((h & 2) === 0 ? v : -v);
}

function noise3D(x: number, y: number, z: number): number {
  const xi = Math.floor(x) & 255;
  const yi = Math.floor(y) & 255;
  const zi = Math.floor(z) & 255;

  const xf = x - Math.floor(x);
  const yf = y - Math.floor(y);
  const zf = z - Math.floor(z);

  const u = fade(xf);
  const v = fade(yf);
  const w = fade(zf);

  const a = PERM[xi] + yi;
  const aa = PERM[a] + zi;
  const ab = PERM[a + 1] + zi;
  const b = PERM[xi + 1] + yi;
  const ba = PERM[b] + zi;
  const bb = PERM[b + 1] + zi;

  const x1 = lerp(
    lerp(grad3(PERM[aa], xf, yf, zf), grad3(PERM[ba], xf - 1, yf, zf), u),
    lerp(grad3(PERM[ab], xf, yf - 1, zf), grad3(PERM[bb], xf - 1, yf - 1, zf), u),
    v,
  );
  const x2 = lerp(
    lerp(grad3(PERM[aa + 1], xf, yf, zf - 1), grad3(PERM[ba + 1], xf - 1, yf, zf - 1), u),
    lerp(grad3(PERM[ab + 1], xf, yf - 1, zf - 1), grad3(PERM[bb + 1], xf - 1, yf - 1, zf - 1), u),
    v,
  );

  return lerp(x1, x2, w);
}

function fbm3D(x: number, y: number, z: number, octaves = 3): number {
  let sum = 0;
  let amp = 0.5;
  let freq = 1;
  let norm = 0;
  for (let i = 0; i < octaves; i++) {
    sum += amp * noise3D(x * freq, y * freq, z * freq);
    norm += amp;
    amp *= 0.5;
    freq *= 2.04;
  }
  return norm > 0 ? sum / norm : 0;
}

function ridged3D(x: number, y: number, z: number): number {
  const wx = fbm3D(x * 1.15 + 3.1, y * 1.15 - 1.7, z * 1.15 + 5.4, 2);
  const wy = fbm3D(x * 1.15 - 4.2, y * 1.15 + 6.3, z * 1.15 - 2.8, 2);
  const wz = fbm3D(x * 1.15 + 7.9, y * 1.15 + 2.1, z * 1.15 - 6.1, 2);

  const px = x + wx * 0.56;
  const py = y + wy * 0.56;
  const pz = z + wz * 0.56;

  const n1 = Math.abs(noise3D(px * 2.55, py * 2.55, pz * 2.55));
  const g1 = Math.pow(Math.min(1, n1 * 1.35), 0.64);

  const n2 = Math.abs(noise3D(px * 4.75 + 11.3, py * 4.75 - 7.1, pz * 4.75 + 3.9));
  const g2 = Math.pow(Math.min(1, n2 * 1.35), 0.72);

  const n3 = Math.abs(noise3D(px * 8.4 - 5.2, py * 8.4 + 9.4, pz * 8.4 - 1.8));
  const g3 = Math.pow(Math.min(1, n3 * 1.35), 0.76);

  return clamp01(g1 * (0.7 + 0.3 * g2) * (0.87 + 0.13 * g3));
}

function createPrng(seedInit: number): () => number {
  let s = seedInit >>> 0;
  return () => {
    s = (Math.imul(s, 1664525) + 1013904223) >>> 0;
    return s / 4294967296;
  };
}

// ============================================================================
// 2. Anatomical Brain, Cerebellum & Brainstem Geometry + Sampling
// ============================================================================

function sculptHemisphereSurface(
  side: -1 | 1,
  ux: number,
  uy: number,
  uz: number,
): { x: number; y: number; z: number; sylvian: number; central: number } {
  const sx = side * ux;
  const medialFlat = 0.018 + 0.018 * (sx + 1.0);
  const lateralArch = 0.036 + 0.784 * Math.pow(Math.max(0, sx), 0.9);
  const latBlend = smoothstep(-0.18, 0.16, sx);
  let x = side * lerp(medialFlat, lateralArch, latBlend);

  let y = uy * 0.88;
  const z = uz * 1.32;

  if (z > 0.25) {
    const frontT = smoothstep(0.25, 1.32, z);
    x *= 1.0 - frontT * 0.24;
    y -= frontT * 0.085 * smoothstep(-0.1, 0.85, uy);
  }

  if (z < -0.2) {
    const backT = smoothstep(-0.2, -1.32, z);
    x *= 1.0 - backT * 0.18;
    y += backT * smoothstep(-0.08, -0.78, uy) * 0.24;
  }

  if (y < -0.18) {
    y = -0.18 + (y + 0.18) * 0.54;
  }

  // Distinct temporal lobe bulge
  const tempZ = Math.exp(-Math.pow((z - 0.14) / 0.34, 2));
  const tempY = Math.exp(-Math.pow((y + 0.26) / 0.19, 2));
  const tempLat = smoothstep(0.18, 0.72, sx);
  const temporal = tempZ * tempY * tempLat;
  x += side * temporal * 0.13;
  y -= temporal * 0.12;

  // Sylvian fissure indentation above temporal lobe
  const sylvZ = Math.exp(-Math.pow((z - 0.24) / 0.33, 2));
  const sylvY = Math.exp(-Math.pow((y - 0.015) / 0.09, 2));
  const sylvLat = smoothstep(0.22, 0.76, sx);
  const sylvian = sylvZ * sylvY * sylvLat;
  x -= side * sylvian * 0.105;
  y -= sylvian * 0.024;

  // Subtle central sulcus
  const centralZ = Math.exp(-Math.pow((z + 0.04) / 0.085, 2));
  const centralY = smoothstep(0.12, 0.75, y);
  const centralLat = smoothstep(0.12, 0.75, sx);
  const central = centralZ * centralY * centralLat;
  y -= central * 0.022;

  return { x, y, z, sylvian, central };
}

function sculptCerebellumSurface(
  side: -1 | 1,
  ux: number,
  uy: number,
  uz: number,
): { x: number; y: number; z: number; cx: number; cy: number; cz: number } {
  const cx = side * 0.23;
  const cy = -0.56;
  const cz = -0.56;

  let x = cx + ux * 0.23;
  const y = cy + uy * 0.175;
  const z = cz + uz * 0.235;

  if (side * ux < 0) {
    x = side * Math.max(0.025, Math.abs(x) * 0.85);
  }

  return { x, y, z, cx, cy, cz };
}

function createBrainstemCurve(): THREE.CatmullRomCurve3 {
  return new THREE.CatmullRomCurve3([
    new THREE.Vector3(0, -0.44, -0.24),
    new THREE.Vector3(0, -0.62, -0.225),
    new THREE.Vector3(0, -0.88, -0.275),
    new THREE.Vector3(0, -1.16, -0.34),
  ]);
}

function brainstemRadiusAt(t: number): number {
  const taper = lerp(0.145, 0.086, Math.pow(clamp01(t), 0.92));
  const ponsBulge = Math.exp(-Math.pow((t - 0.24) / 0.16, 2)) * 0.032;
  return taper + ponsBulge;
}

function weldIcosahedron(detail: number): THREE.BufferGeometry {
  const src = new THREE.IcosahedronGeometry(1.0, detail);
  const posAttr = src.getAttribute('position');
  const vertMap = new Map<string, number>();
  const uniquePositions: number[] = [];
  const indices: number[] = [];

  for (let i = 0; i < posAttr.count; i++) {
    const x = posAttr.getX(i);
    const y = posAttr.getY(i);
    const z = posAttr.getZ(i);
    const key = `${Math.round(x * 1e4)},${Math.round(y * 1e4)},${Math.round(z * 1e4)}`;
    let idx = vertMap.get(key);
    if (idx === undefined) {
      idx = uniquePositions.length / 3;
      vertMap.set(key, idx);
      uniquePositions.push(x, y, z);
    }
    indices.push(idx);
  }
  src.dispose();

  const indexed = new THREE.BufferGeometry();
  indexed.setAttribute('position', new THREE.Float32BufferAttribute(uniquePositions, 3));
  indexed.setIndex(indices);
  return indexed;
}

function buildHemisphereGeometry(side: -1 | 1): THREE.BufferGeometry {
  const geometry = weldIcosahedron(24);
  const pos = geometry.getAttribute('position') as THREE.BufferAttribute;
  const count = pos.count;

  const folds = new Float32Array(count);
  const localPositions = new Float32Array(count * 3);

  for (let i = 0; i < count; i++) {
    const { x, y, z, sylvian, central } = sculptHemisphereSurface(
      side,
      pos.getX(i),
      pos.getY(i),
      pos.getZ(i),
    );

    localPositions[i * 3] = x;
    localPositions[i * 3 + 1] = y;
    localPositions[i * 3 + 2] = z;

    const rawFold = ridged3D(x * 1.42, y * 1.42, z * 1.42);
    const wallMask = 0.34 + 0.66 * smoothstep(0.055, 0.19, Math.abs(x));

    const ox = x - side * 0.24;
    const oy = y;
    const oz = z * 0.76;
    const oLen = Math.hypot(ox, oy, oz) || 1;

    const disp = (rawFold - 0.44) * 0.082 * wallMask;
    let fx = x + (ox / oLen) * disp;
    const fy = y + (oy / oLen) * disp;
    const fz = z + (oz / oLen) * disp;

    if (side * fx < 0.018) {
      fx = side * 0.018;
    }

    pos.setXYZ(i, fx, fy, fz);
    folds[i] = clamp01(rawFold * (1.0 - sylvian * 0.52) * (1.0 - central * 0.32));
  }

  geometry.setAttribute('aFold', new THREE.BufferAttribute(folds, 1));
  geometry.setAttribute('aLocalPos', new THREE.BufferAttribute(localPositions, 3));
  geometry.computeVertexNormals();
  return geometry;
}

function buildCerebellumGeometry(side: -1 | 1): THREE.BufferGeometry {
  const geometry = weldIcosahedron(12);
  const pos = geometry.getAttribute('position') as THREE.BufferAttribute;
  const count = pos.count;

  const folds = new Float32Array(count);
  const localPositions = new Float32Array(count * 3);

  for (let i = 0; i < count; i++) {
    let { x, y, z, cx, cy, cz } = sculptCerebellumSurface(
      side,
      pos.getX(i),
      pos.getY(i),
      pos.getZ(i),
    );

    localPositions[i * 3] = x;
    localPositions[i * 3 + 1] = y;
    localPositions[i * 3 + 2] = z;

    const warp = fbm3D(x * 3.4, y * 3.4, z * 3.4, 2) * 2.2;
    const folia = 0.5 + 0.5 * Math.sin(y * 36.0 + warp);
    const foliaSharp = Math.pow(folia, 0.78);

    const ox = x - cx;
    const oy = y - cy;
    const oz = z - cz;
    const oLen = Math.hypot(ox, oy, oz) || 1;
    const disp = (foliaSharp - 0.5) * 0.025;

    x += (ox / oLen) * disp;
    y += (oy / oLen) * disp;
    z += (oz / oLen) * disp;

    pos.setXYZ(i, x, y, z);
    folds[i] = foliaSharp;
  }

  geometry.setAttribute('aFold', new THREE.BufferAttribute(folds, 1));
  geometry.setAttribute('aLocalPos', new THREE.BufferAttribute(localPositions, 3));
  geometry.computeVertexNormals();
  return geometry;
}

function buildBrainstemGeometry(curve: THREE.CatmullRomCurve3): THREE.BufferGeometry {
  const heightSegs = 24;
  const radialSegs = 28;
  const frames = curve.computeFrenetFrames(heightSegs, false);

  const positions: number[] = [];
  const folds: number[] = [];
  const localPositions: number[] = [];
  const indices: number[] = [];

  for (let i = 0; i <= heightSegs; i++) {
    const t = i / heightSegs;
    const center = curve.getPointAt(t);
    const radius = brainstemRadiusAt(t);
    const N = frames.normals[i];
    const B = frames.binormals[i];

    // Gentle organic anterior-posterior flattening
    for (let j = 0; j < radialSegs; j++) {
      const theta = (j / radialSegs) * Math.PI * 2;
      const cosT = Math.cos(theta);
      const sinT = Math.sin(theta);

      const ridge = 0.5 + 0.5 * Math.cos(theta * 6.0 + t * 2.2);
      const r = radius * (0.96 + ridge * 0.05);

      const vx = center.x + (N.x * cosT + B.x * sinT) * r * 0.94;
      const vy = center.y + (N.y * cosT + B.y * sinT) * r;
      const vz = center.z + (N.z * cosT + B.z * sinT) * r * 1.06;

      positions.push(vx, vy, vz);
      localPositions.push(vx, vy, vz);
      folds.push(0.35 + 0.65 * ridge);
    }
  }

  for (let i = 0; i < heightSegs; i++) {
    const rowA = i * radialSegs;
    const rowB = (i + 1) * radialSegs;
    for (let j = 0; j < radialSegs; j++) {
      const nextJ = (j + 1) % radialSegs;
      const a = rowA + j;
      const b = rowA + nextJ;
      const c = rowB + nextJ;
      const d = rowB + j;
      indices.push(a, b, d);
      indices.push(b, c, d);
    }
  }

  // Bottom rounded cap center
  const bottomCenter = curve.getPointAt(1);
  const bottomIdx = positions.length / 3;
  positions.push(bottomCenter.x, bottomCenter.y - 0.025, bottomCenter.z);
  localPositions.push(bottomCenter.x, bottomCenter.y - 0.025, bottomCenter.z);
  folds.push(0.5);
  const lastRow = heightSegs * radialSegs;
  for (let j = 0; j < radialSegs; j++) {
    indices.push(lastRow + j, lastRow + ((j + 1) % radialSegs), bottomIdx);
  }

  const geometry = new THREE.BufferGeometry();
  geometry.setAttribute('position', new THREE.Float32BufferAttribute(positions, 3));
  geometry.setAttribute('aFold', new THREE.Float32BufferAttribute(folds, 1));
  geometry.setAttribute('aLocalPos', new THREE.Float32BufferAttribute(localPositions, 3));
  geometry.setIndex(indices);
  geometry.computeVertexNormals();
  return geometry;
}

// ============================================================================
// 3. Connectome Graph Construction (Nodes, Hubs, Edges, Photons)
// ============================================================================

interface ConnectomeNode {
  pos: THREE.Vector3;
  color: THREE.Color;
  lobe: 1 | 2 | 3 | 4;
  isHub: boolean;
  region: 'cortex' | 'interior' | 'cerebellum' | 'stem';
}

interface ConnectomeEdge {
  a: number;
  b: number;
}

function classifyLobe(x: number, y: number): 1 | 2 | 3 | 4 {
  if (x < 0) return y >= 0 ? 1 : 2;
  return y >= 0 ? 3 : 4;
}

function computeRegionColor(
  x: number,
  y: number,
  z: number,
  isHub: boolean,
  randVal: number,
  region: ConnectomeNode['region'],
): THREE.Color {
  const col = new THREE.Color();

  if (region === 'stem') {
    col.copy(PALETTE.blue).lerp(PALETTE.cyan, 0.3 + randVal * 0.35);
    if (z > -0.26 && y > -0.78 && randVal > 0.52) {
      col.lerp(PALETTE.gold, 0.65);
    }
    return col;
  }

  if (region === 'cerebellum') {
    if (x < 0) {
      col.copy(PALETTE.blue).lerp(PALETTE.cyan, randVal * 0.45);
    } else {
      col.copy(PALETTE.violet).lerp(PALETTE.magenta, 0.3 + randVal * 0.4);
    }
    return col;
  }

  if (x < 0) {
    // Left hemisphere: icy cyan upper, electric blue lower
    const upperT = smoothstep(-0.28, 0.36, y);
    col.copy(PALETTE.blue).lerp(PALETTE.cyan, upperT * 0.92);
    if (randVal > 0.78) {
      col.lerp(PALETTE.violet, 0.32);
    }
  } else {
    // Right hemisphere: glowing violet + magenta-pink
    const magMix = smoothstep(-0.35, 0.7, -z) * 0.48 + (randVal > 0.55 ? 0.35 : 0.12);
    col.copy(PALETTE.violet).lerp(PALETTE.magenta, clamp01(magMix));
  }

  // Prominent warm radiant orange-gold on front-lower nodes and key hubs
  const frontLower = smoothstep(-0.02, 0.72, z) * (1.0 - smoothstep(-0.18, 0.34, y));
  const goldBias = x >= 0 ? 1.0 : 0.55;
  const goldWeight = clamp01(frontLower * goldBias * 1.15);
  if (goldWeight > 0.08) {
    col.lerp(PALETTE.gold, goldWeight * 0.92);
  } else if (isHub && randVal > 0.68) {
    col.lerp(PALETTE.gold, 0.85);
  }

  return col;
}

function buildConnectomeGraph(stemCurve: THREE.CatmullRomCurve3): {
  nodes: ConnectomeNode[];
  edges: ConnectomeEdge[];
  adjacency: number[][];
  hubIndices: number[];
} {
  const rand = createPrng(20261217);
  const nodes: ConnectomeNode[] = [];

  const canPlace = (candidate: THREE.Vector3, minDist: number): boolean => {
    const minSq = minDist * minDist;
    for (let i = 0; i < nodes.length; i++) {
      if (nodes[i].pos.distanceToSquared(candidate) < minSq) {
        return false;
      }
    }
    return true;
  };

  const sampleRegion = (
    targetCount: number,
    minDistInit: number,
    region: ConnectomeNode['region'],
    generator: (idx: number) => THREE.Vector3,
  ) => {
    let added = 0;
    let minDist = minDistInit;
    let attempts = 0;
    while (added < targetCount && attempts < targetCount * 90) {
      attempts++;
      if (attempts === targetCount * 35) minDist = minDistInit * 0.9;
      if (attempts === targetCount * 65) minDist = minDistInit * 0.8;

      const candidate = generator(added);
      if (!canPlace(candidate, minDist)) continue;

      nodes.push({
        pos: candidate,
        color: new THREE.Color(),
        lobe: classifyLobe(candidate.x, candidate.y),
        isHub: false,
        region,
      });
      added++;
    }
  };

  const randomUnitSphere = (): [number, number, number] => {
    const u = rand() * 2 - 1;
    const phi = rand() * Math.PI * 2;
    const r = Math.sqrt(Math.max(0, 1 - u * u));
    return [r * Math.cos(phi), u, r * Math.sin(phi)];
  };

  // 1. ~185 Cortical surface & sub-surface nodes
  sampleRegion(185, 0.145, 'cortex', (idx) => {
    const side: -1 | 1 = idx % 2 === 0 ? -1 : 1;
    const [ux, uy, uz] = randomUnitSphere();
    const s = sculptHemisphereSurface(side, ux, uy, uz);
    const scale = 0.91 + rand() * 0.09;
    const cx = side * 0.24;
    const x = lerp(cx, s.x, scale);
    const y = lerp(0.02, s.y, scale);
    const z = lerp(0, s.z, scale);
    return new THREE.Vector3(side * Math.max(0.045, Math.abs(x)), y, z);
  });

  // 2. ~61 Deep interior cerebral nodes
  sampleRegion(61, 0.145, 'interior', (idx) => {
    const side: -1 | 1 = idx % 2 === 0 ? -1 : 1;
    const [ux, uy, uz] = randomUnitSphere();
    const s = sculptHemisphereSurface(side, ux, uy, uz);
    const scale = 0.36 + Math.pow(rand(), 0.72) * 0.5;
    const cx = side * 0.25;
    const x = lerp(cx, s.x, scale);
    const y = lerp(0.04, s.y, scale);
    const z = lerp(0, s.z, scale);
    return new THREE.Vector3(side * Math.max(0.06, Math.abs(x)), y, z);
  });

  // 3. ~20 Left & right cerebellum nodes
  sampleRegion(20, 0.14, 'cerebellum', (idx) => {
    const side: -1 | 1 = idx % 2 === 0 ? -1 : 1;
    const [ux, uy, uz] = randomUnitSphere();
    const s = sculptCerebellumSurface(side, ux, uy, uz);
    const scale = 0.58 + rand() * 0.4;
    return new THREE.Vector3(
      lerp(s.cx, s.x, scale),
      lerp(s.cy, s.y, scale),
      lerp(s.cz, s.z, scale),
    );
  });

  // 4. ~14 Curving brainstem nodes
  sampleRegion(14, 0.132, 'stem', () => {
    const t = 0.04 + rand() * 0.94;
    const center = stemCurve.getPointAt(t);
    const rad = brainstemRadiusAt(t) * (0.42 + rand() * 0.55);
    const angle = rand() * Math.PI * 2;
    return new THREE.Vector3(
      center.x + Math.cos(angle) * rad,
      center.y,
      center.z + Math.sin(angle) * rad,
    );
  });

  // Assign ~18 well-spaced Radiant Hub Stars distributed across all 4 lobes
  const hubIndices: number[] = [];
  const targetHubs = 18;
  const lobesOrder: Array<1 | 2 | 3 | 4> = [1, 2, 3, 4];

  // Seed 4 hubs per lobe first via farthest-point sampling inside each lobe, then 2 global hubs
  for (let pass = 0; pass < targetHubs; pass++) {
    const requiredLobe = pass < 16 ? lobesOrder[pass % 4] : null;
    let bestIdx = -1;
    let bestScore = -1;

    for (let i = 0; i < nodes.length; i++) {
      const node = nodes[i];
      if (node.isHub) continue;
      if (requiredLobe !== null && node.lobe !== requiredLobe) continue;
      if (pass < 16 && node.region === 'stem') continue;

      let nearestHubDistSq = 99;
      for (let h = 0; h < hubIndices.length; h++) {
        const dSq = node.pos.distanceToSquared(nodes[hubIndices[h]].pos);
        if (dSq < nearestHubDistSq) nearestHubDistSq = dSq;
      }

      // Prefer prominent outer/upper or anterior-lower nodes slightly
      const prominence = node.region === 'cortex' ? 1.12 : 0.88;
      const score = nearestHubDistSq * prominence + rand() * 0.015;
      if (score > bestScore) {
        bestScore = score;
        bestIdx = i;
      }
    }

    if (bestIdx !== -1) {
      nodes[bestIdx].isHub = true;
      hubIndices.push(bestIdx);
    }
  }

  // Assign regional GNN colors after hub placement
  for (let i = 0; i < nodes.length; i++) {
    const n = nodes[i];
    n.color.copy(computeRegionColor(n.pos.x, n.pos.y, n.pos.z, n.isHub, rand(), n.region));
  }

  // Build ~700 crisp 3D graph edges (4-5 nearest neighbors within maxDist ~ 0.36)
  const edges: ConnectomeEdge[] = [];
  const edgeSet = new Set<string>();
  const adjacency: number[][] = Array.from({ length: nodes.length }, () => []);
  const maxDistSq = 0.36 * 0.36;
  const fallbackDistSq = 0.44 * 0.44;

  const addEdge = (i: number, j: number) => {
    const lo = i < j ? i : j;
    const hi = i < j ? j : i;
    const key = `${lo}:${hi}`;
    if (edgeSet.has(key)) return;
    edgeSet.add(key);
    edges.push({ a: lo, b: hi });
    adjacency[lo].push(hi);
    adjacency[hi].push(lo);
  };

  for (let i = 0; i < nodes.length; i++) {
    const neighbors: Array<{ idx: number; dSq: number }> = [];
    for (let j = 0; j < nodes.length; j++) {
      if (i === j) continue;
      const dSq = nodes[i].pos.distanceToSquared(nodes[j].pos);
      if (dSq <= fallbackDistSq) {
        neighbors.push({ idx: j, dSq });
      }
    }
    neighbors.sort((a, b) => a.dSq - b.dSq);

    const kTarget = i % 3 === 0 ? 5 : 4;
    let linked = 0;
    for (let n = 0; n < neighbors.length && linked < kTarget; n++) {
      const cand = neighbors[n];
      if (cand.dSq <= maxDistSq || linked < 2) {
        addEdge(i, cand.idx);
        linked++;
      }
    }
  }

  return { nodes, edges, adjacency, hubIndices };
}

// ============================================================================
// 4. WebGL1/WebGL2 Safe Shaders
// ============================================================================

const ENVELOPE_VERTEX_SHADER = `
  attribute float aFold;
  attribute vec3 aLocalPos;

  uniform float uTime;
  uniform float uActiveLobe;
  uniform float uHoverMix;

  varying float vFold;
  varying vec3 vLocalPos;
  varying vec3 vNormal;
  varying vec3 vViewPos;

  float lobeMask3D(vec3 p, float lobeId) {
    if (lobeId < 0.5) return 0.0;
    float left = 1.0 - smoothstep(-0.18, 0.12, p.x);
    float right = smoothstep(-0.12, 0.18, p.x);
    float top = smoothstep(-0.12, 0.18, p.y);
    float bottom = 1.0 - smoothstep(-0.18, 0.12, p.y);
    if (lobeId < 1.5) return left * top;
    if (lobeId < 2.5) return left * bottom;
    if (lobeId < 3.5) return right * top;
    return right * bottom;
  }

  void main() {
    vFold = aFold;
    vLocalPos = aLocalPos;

    float mask = lobeMask3D(aLocalPos, uActiveLobe);
    float breath = sin(uTime * 1.15 - aLocalPos.z * 2.4 + aLocalPos.y * 1.8) * 0.0025 * aFold;
    vec3 displaced = position + normal * (breath + mask * uHoverMix * 0.01);

    vNormal = normalize(normalMatrix * normal);
    vec4 mvPos = modelViewMatrix * vec4(displaced, 1.0);
    vViewPos = -mvPos.xyz;
    gl_Position = projectionMatrix * mvPos;
  }
`;

const ENVELOPE_FRAGMENT_SHADER = `
  uniform float uActiveLobe;
  uniform float uHoverMix;
  uniform vec3 uWaveOrigin;
  uniform float uWaveRadius;
  uniform float uWaveStrength;
  uniform vec3 uWaveColor;

  varying float vFold;
  varying vec3 vLocalPos;
  varying vec3 vNormal;
  varying vec3 vViewPos;

  float lobeMask3D(vec3 p, float lobeId) {
    if (lobeId < 0.5) return 0.0;
    float left = 1.0 - smoothstep(-0.18, 0.12, p.x);
    float right = smoothstep(-0.12, 0.18, p.x);
    float top = smoothstep(-0.12, 0.18, p.y);
    float bottom = 1.0 - smoothstep(-0.18, 0.12, p.y);
    if (lobeId < 1.5) return left * top;
    if (lobeId < 2.5) return left * bottom;
    if (lobeId < 3.5) return right * top;
    return right * bottom;
  }

  void main() {
    vec3 N = normalize(vNormal);
    vec3 V = normalize(vViewPos);

    float ndotv = clamp(abs(dot(N, V)), 0.0, 1.0);
    float rim = pow(1.0 - ndotv, 3.2) * 0.24;
    float foldGlint = pow(clamp(vFold, 0.0, 1.0), 2.2) * pow(1.0 - ndotv, 1.6) * 0.075;

    // Electric-blue / cyan / violet translucent membrane hue
    float hemiMix = smoothstep(-0.22, 0.22, vLocalPos.x);
    vec3 leftHue = mix(vec3(0.239, 0.663, 1.0), vec3(0.369, 0.949, 1.0), smoothstep(-0.3, 0.5, vLocalPos.y));
    vec3 rightHue = mix(vec3(0.38, 0.58, 1.0), vec3(0.725, 0.459, 1.0), 0.72);
    vec3 envColor = mix(leftHue, rightHue, hemiMix);

    // Subtle message-passing wave sheen across outer envelope
    float waveDist = abs(length(vLocalPos - uWaveOrigin) - uWaveRadius);
    float waveBand = exp(-waveDist * waveDist * 16.0) * uWaveStrength;
    envColor = mix(envColor, uWaveColor, waveBand * 0.55);

    float hoverMask = lobeMask3D(vLocalPos, uActiveLobe) * uHoverMix;
    float alpha = clamp(0.032 + rim + foldGlint + waveBand * 0.065 + hoverMask * (0.04 + rim * 0.7), 0.03, 0.36);

    gl_FragColor = vec4(envColor * (0.85 + waveBand * 0.7 + hoverMask * 0.45), alpha);
  }
`;

const NODES_VERTEX_SHADER = `
  attribute float aLobe;
  attribute float aPhase;
  attribute float aSize;
  attribute float aIsHub;
  attribute vec3 aColor;

  uniform float uTime;
  uniform float uPixelRatio;
  uniform float uActiveLobe;
  uniform float uHoverMix;
  uniform vec3 uWaveOrigin;
  uniform float uWaveRadius;
  uniform float uWaveStrength;

  varying vec3 vColor;
  varying float vAlpha;
  varying float vIsHub;
  varying float vWave;

  void main() {
    float isHovered = 1.0 - step(0.4, abs(aLobe - uActiveLobe));
    float activeBoost = step(0.5, uActiveLobe) * isHovered * uHoverMix;
    float dimOthers = step(0.5, uActiveLobe) * (1.0 - isHovered) * uHoverMix * 0.22;

    float distToWave = abs(length(position - uWaveOrigin) - uWaveRadius);
    float waveBand = exp(-distToWave * distToWave * 18.0) * uWaveStrength;

    float pulse = 0.78 + 0.22 * sin(uTime * 1.85 + aPhase);
    vColor = aColor;
    vIsHub = aIsHub;
    vWave = waveBand;
    vAlpha = clamp(pulse - dimOthers + activeBoost * 0.36 + waveBand * 0.72, 0.25, 1.0);

    vec4 mvPos = modelViewMatrix * vec4(position, 1.0);
    gl_Position = projectionMatrix * mvPos;

    float scale = 1.0 + waveBand * (0.58 + aIsHub * 0.25) + activeBoost * 0.36;
    gl_PointSize = aSize * scale * uPixelRatio * (4.6 / max(1.1, -mvPos.z));
  }
`;

const NODES_FRAGMENT_SHADER = `
  uniform vec3 uWaveColor;

  varying vec3 vColor;
  varying float vAlpha;
  varying float vIsHub;
  varying float vWave;

  void main() {
    vec2 uv = gl_PointCoord - vec2(0.5);
    float dist = length(uv);
    if (dist > 0.5) discard;

    float edgeFade = smoothstep(0.5, 0.28, dist);
    float core = exp(-dist * dist * 165.0);
    float halo = exp(-dist * dist * 20.0) * (0.48 + vIsHub * 0.22);

    // Delicate 4-point optical cross star-flare on hub nodes
    float spikeH = exp(-abs(uv.y) * 42.0) * exp(-abs(uv.x) * 7.2);
    float spikeV = exp(-abs(uv.x) * 42.0) * exp(-abs(uv.y) * 7.2);
    float flare = (spikeH + spikeV) * vIsHub * 0.92 * smoothstep(0.5, 0.14, dist);

    float intensity = (core + halo + flare) * edgeFade;
    vec3 baseCol = mix(vColor, uWaveColor, clamp(vWave * 0.65, 0.0, 0.8));
    vec3 hotCol = mix(baseCol, vec3(1.0), clamp(core * 0.92 + flare * 0.52 + vWave * 0.22, 0.0, 1.0));

    float alpha = clamp(intensity * vAlpha, 0.0, 1.0);
    gl_FragColor = vec4(hotCol, alpha);
  }
`;

const EDGES_VERTEX_SHADER = `
  attribute float aLobe;
  attribute vec3 aColor;

  varying vec3 vColor;
  varying vec3 vLocalPos;
  varying float vLobe;

  void main() {
    vColor = aColor;
    vLocalPos = position;
    vLobe = aLobe;
    gl_Position = projectionMatrix * modelViewMatrix * vec4(position, 1.0);
  }
`;

const EDGES_FRAGMENT_SHADER = `
  uniform float uActiveLobe;
  uniform float uHoverMix;
  uniform vec3 uWaveOrigin;
  uniform float uWaveRadius;
  uniform float uWaveStrength;
  uniform vec3 uWaveColor;

  varying vec3 vColor;
  varying vec3 vLocalPos;
  varying float vLobe;

  void main() {
    float isHovered = 1.0 - step(0.4, abs(vLobe - uActiveLobe));
    float activeBoost = step(0.5, uActiveLobe) * isHovered * uHoverMix;
    float dimOthers = step(0.5, uActiveLobe) * (1.0 - isHovered) * uHoverMix * 0.08;

    float distToWave = abs(length(vLocalPos - uWaveOrigin) - uWaveRadius);
    float waveBand = exp(-distToWave * distToWave * 22.0) * uWaveStrength;

    vec3 edgeCol = mix(vColor, uWaveColor, clamp(waveBand * 0.82, 0.0, 0.9));
    edgeCol = mix(edgeCol, vec3(1.0), waveBand * 0.25);

    float baseAlpha = 0.27 + activeBoost * 0.24 - dimOthers;
    float alpha = clamp(baseAlpha + waveBand * 0.65, 0.08, 0.98);

    gl_FragColor = vec4(edgeCol, alpha);
  }
`;

const PHOTONS_VERTEX_SHADER = `
  attribute float aSize;
  attribute float aAlpha;
  attribute vec3 aColor;

  uniform float uPixelRatio;

  varying vec3 vColor;
  varying float vAlpha;

  void main() {
    vColor = aColor;
    vAlpha = aAlpha;
    vec4 mvPos = modelViewMatrix * vec4(position, 1.0);
    gl_Position = projectionMatrix * mvPos;
    gl_PointSize = aSize * uPixelRatio * (4.6 / max(1.1, -mvPos.z));
  }
`;

const PHOTONS_FRAGMENT_SHADER = `
  varying vec3 vColor;
  varying float vAlpha;

  void main() {
    vec2 uv = gl_PointCoord - vec2(0.5);
    float dist = length(uv);
    if (dist > 0.5) discard;

    float edgeFade = smoothstep(0.5, 0.22, dist);
    float core = exp(-dist * dist * 90.0);
    float halo = exp(-dist * dist * 16.0) * 0.5;
    vec3 col = mix(vColor, vec3(1.0), core * 0.72);
    float alpha = clamp((core + halo) * edgeFade * vAlpha, 0.0, 1.0);
    gl_FragColor = vec4(col, alpha);
  }
`;

const DUST_VERTEX_SHADER = `
  attribute float aPhase;
  attribute float aSize;
  attribute vec3 aColor;

  uniform float uTime;
  uniform float uPixelRatio;

  varying vec3 vColor;
  varying float vAlpha;

  void main() {
    float t = uTime * 0.35 + aPhase;
    vec3 pos = position;
    pos.x += sin(t * 0.9 + aPhase) * 0.045;
    pos.y += cos(t * 0.75 + aPhase * 1.3) * 0.045;
    pos.z += sin(t * 0.65 + aPhase * 0.8) * 0.045;

    vColor = aColor;
    vAlpha = 0.22 + 0.18 * sin(t * 1.6 + aPhase * 2.1);

    vec4 mvPos = modelViewMatrix * vec4(pos, 1.0);
    gl_Position = projectionMatrix * mvPos;
    gl_PointSize = aSize * uPixelRatio * (4.4 / max(1.2, -mvPos.z));
  }
`;

// ============================================================================
// 5. Component
// ============================================================================

export function Cortex3D({ activeLobe, paused, onSelectLobe }: Cortex3DProps) {
  const containerRef = useRef<HTMLDivElement | null>(null);
  const fallbackInnerRef = useRef<HTMLDivElement | null>(null);
  const onSelectLobeRef = useRef(onSelectLobe);
  onSelectLobeRef.current = onSelectLobe;

  const [useFallback, setUseFallback] = useState(false);
  const [dragging, setDragging] = useState(false);

  const activeLobeRef = useRef<LobeId>(activeLobe);
  const pausedRef = useRef<boolean>(paused);
  const pendingLobeWaveRef = useRef<LobeId>(0);
  activeLobeRef.current = activeLobe;
  pausedRef.current = paused;

  useEffect(() => {
    if (activeLobe !== 0) {
      pendingLobeWaveRef.current = activeLobe;
    }
  }, [activeLobe]);

  const pointerStateRef = useRef({
    hoverX: 0,
    hoverY: 0,
    isDragging: false,
    dragStartX: 0,
    dragStartY: 0,
    lastClientX: 0,
    lastClientY: 0,
    lastMoveTime: 0,
    orbitX: INITIAL_ORBIT_X,
    orbitY: INITIAL_ORBIT_Y,
    targetOrbitX: INITIAL_ORBIT_X,
    targetOrbitY: INITIAL_ORBIT_Y,
    velX: 0,
    velY: 0,
    parallaxX: 0,
    parallaxY: 0,
    travelDist: 0,
    clickNdcX: 0,
    clickNdcY: 0,
    pendingClickRaycast: false,
  });

  useEffect(() => {
    if (useFallback) return;
    const container = containerRef.current;
    if (!container) return;

    let renderer: THREE.WebGLRenderer;
    try {
      renderer = new THREE.WebGLRenderer({
        antialias: true,
        alpha: true,
        powerPreference: 'high-performance',
      });
    } catch {
      setUseFallback(true);
      return;
    }

    const pixelRatio = Math.min(window.devicePixelRatio || 1, 2);
    renderer.setPixelRatio(pixelRatio);
    renderer.setClearColor(0x000000, 0);
    renderer.domElement.style.width = '100%';
    renderer.domElement.style.height = '100%';
    renderer.domElement.style.display = 'block';
    container.appendChild(renderer.domElement);

    const scene = new THREE.Scene();
    const camera = new THREE.PerspectiveCamera(36, 1, 0.1, 40);
    camera.position.set(0, -0.05, 5.15);

    const brainGroup = new THREE.Group();
    scene.add(brainGroup);

    const geometriesToDispose: THREE.BufferGeometry[] = [];
    const materialsToDispose: THREE.Material[] = [];

    const stemCurve = createBrainstemCurve();
    const { nodes, edges, adjacency, hubIndices } = buildConnectomeGraph(stemCurve);

    // Shared message-passing wave uniforms
    const waveOriginUniform = { value: new THREE.Vector3(0, 0.2, 0.2) };
    const waveRadiusUniform = { value: 0 };
    const waveStrengthUniform = { value: 0 };
    const waveColorUniform = { value: PALETTE.cyan.clone() };

    // ------------------------------------------------------------------------
    // Layer 1: Ghostly Translucent Fresnel Brain Envelope (Brain + Cerebellum + Stem)
    // ------------------------------------------------------------------------
    const envelopeUniforms = {
      uTime: { value: 0 },
      uActiveLobe: { value: 0 },
      uHoverMix: { value: 0 },
      uWaveOrigin: waveOriginUniform,
      uWaveRadius: waveRadiusUniform,
      uWaveStrength: waveStrengthUniform,
      uWaveColor: waveColorUniform,
    };

    const envelopeMat = new THREE.ShaderMaterial({
      uniforms: envelopeUniforms,
      vertexShader: ENVELOPE_VERTEX_SHADER,
      fragmentShader: ENVELOPE_FRAGMENT_SHADER,
      transparent: true,
      depthWrite: false,
      blending: THREE.AdditiveBlending,
      side: THREE.FrontSide,
    });
    materialsToDispose.push(envelopeMat);

    const leftHemiGeo = buildHemisphereGeometry(-1);
    const rightHemiGeo = buildHemisphereGeometry(1);
    const leftCerebGeo = buildCerebellumGeometry(-1);
    const rightCerebGeo = buildCerebellumGeometry(1);
    const stemGeo = buildBrainstemGeometry(stemCurve);
    geometriesToDispose.push(leftHemiGeo, rightHemiGeo, leftCerebGeo, rightCerebGeo, stemGeo);

    const leftHemiMesh = new THREE.Mesh(leftHemiGeo, envelopeMat);
    const rightHemiMesh = new THREE.Mesh(rightHemiGeo, envelopeMat);
    const leftCerebMesh = new THREE.Mesh(leftCerebGeo, envelopeMat);
    const rightCerebMesh = new THREE.Mesh(rightCerebGeo, envelopeMat);
    const stemMesh = new THREE.Mesh(stemGeo, envelopeMat);

    const envelopeMeshes = [leftHemiMesh, rightHemiMesh, leftCerebMesh, rightCerebMesh, stemMesh];
    envelopeMeshes.forEach((m) => {
      m.renderOrder = 1;
      brainGroup.add(m);
    });

    // ------------------------------------------------------------------------
    // Layer 3: Crisp 3D Connectome Graph Edges (~700 LineSegments)
    // ------------------------------------------------------------------------
    const edgeVertexCount = edges.length * 2;
    const edgePos = new Float32Array(edgeVertexCount * 3);
    const edgeCol = new Float32Array(edgeVertexCount * 3);
    const edgeLobe = new Float32Array(edgeVertexCount);

    for (let e = 0; e < edges.length; e++) {
      const nA = nodes[edges[e].a];
      const nB = nodes[edges[e].b];
      const i0 = e * 2;
      const i1 = i0 + 1;

      edgePos[i0 * 3] = nA.pos.x;
      edgePos[i0 * 3 + 1] = nA.pos.y;
      edgePos[i0 * 3 + 2] = nA.pos.z;
      edgePos[i1 * 3] = nB.pos.x;
      edgePos[i1 * 3 + 1] = nB.pos.y;
      edgePos[i1 * 3 + 2] = nB.pos.z;

      edgeCol[i0 * 3] = nA.color.r;
      edgeCol[i0 * 3 + 1] = nA.color.g;
      edgeCol[i0 * 3 + 2] = nA.color.b;
      edgeCol[i1 * 3] = nB.color.r;
      edgeCol[i1 * 3 + 1] = nB.color.g;
      edgeCol[i1 * 3 + 2] = nB.color.b;

      edgeLobe[i0] = nA.lobe;
      edgeLobe[i1] = nB.lobe;
    }

    const edgeGeo = new THREE.BufferGeometry();
    edgeGeo.setAttribute('position', new THREE.BufferAttribute(edgePos, 3));
    edgeGeo.setAttribute('aColor', new THREE.BufferAttribute(edgeCol, 3));
    edgeGeo.setAttribute('aLobe', new THREE.BufferAttribute(edgeLobe, 1));
    geometriesToDispose.push(edgeGeo);

    const edgeUniforms = {
      uActiveLobe: { value: 0 },
      uHoverMix: { value: 0 },
      uWaveOrigin: waveOriginUniform,
      uWaveRadius: waveRadiusUniform,
      uWaveStrength: waveStrengthUniform,
      uWaveColor: waveColorUniform,
    };

    const edgeMat = new THREE.ShaderMaterial({
      uniforms: edgeUniforms,
      vertexShader: EDGES_VERTEX_SHADER,
      fragmentShader: EDGES_FRAGMENT_SHADER,
      transparent: true,
      depthWrite: false,
      blending: THREE.AdditiveBlending,
    });
    materialsToDispose.push(edgeMat);

    const edgeLines = new THREE.LineSegments(edgeGeo, edgeMat);
    edgeLines.renderOrder = 2;
    brainGroup.add(edgeLines);

    // ------------------------------------------------------------------------
    // Layer 2: Well-Spaced 3D Connectome Graph Nodes (~280 + ~18 Radiant Hubs)
    // ------------------------------------------------------------------------
    const rand = createPrng(987654321);
    const nodeCount = nodes.length;
    const nodePos = new Float32Array(nodeCount * 3);
    const nodeLobe = new Float32Array(nodeCount);
    const nodePhase = new Float32Array(nodeCount);
    const nodeSize = new Float32Array(nodeCount);
    const nodeIsHub = new Float32Array(nodeCount);
    const nodeCol = new Float32Array(nodeCount * 3);

    for (let i = 0; i < nodeCount; i++) {
      const n = nodes[i];
      nodePos[i * 3] = n.pos.x;
      nodePos[i * 3 + 1] = n.pos.y;
      nodePos[i * 3 + 2] = n.pos.z;
      nodeLobe[i] = n.lobe;
      nodePhase[i] = rand() * Math.PI * 2;
      nodeIsHub[i] = n.isHub ? 1 : 0;
      nodeSize[i] = n.isHub ? 28.0 + rand() * 9.0 : 9.5 + rand() * 6.0;
      nodeCol[i * 3] = n.color.r;
      nodeCol[i * 3 + 1] = n.color.g;
      nodeCol[i * 3 + 2] = n.color.b;
    }

    const nodeGeo = new THREE.BufferGeometry();
    nodeGeo.setAttribute('position', new THREE.BufferAttribute(nodePos, 3));
    nodeGeo.setAttribute('aLobe', new THREE.BufferAttribute(nodeLobe, 1));
    nodeGeo.setAttribute('aPhase', new THREE.BufferAttribute(nodePhase, 1));
    nodeGeo.setAttribute('aSize', new THREE.BufferAttribute(nodeSize, 1));
    nodeGeo.setAttribute('aIsHub', new THREE.BufferAttribute(nodeIsHub, 1));
    nodeGeo.setAttribute('aColor', new THREE.BufferAttribute(nodeCol, 3));
    geometriesToDispose.push(nodeGeo);

    const nodeUniforms = {
      uTime: { value: 0 },
      uPixelRatio: { value: pixelRatio },
      uActiveLobe: { value: 0 },
      uHoverMix: { value: 0 },
      uWaveOrigin: waveOriginUniform,
      uWaveRadius: waveRadiusUniform,
      uWaveStrength: waveStrengthUniform,
      uWaveColor: waveColorUniform,
    };

    const nodeMat = new THREE.ShaderMaterial({
      uniforms: nodeUniforms,
      vertexShader: NODES_VERTEX_SHADER,
      fragmentShader: NODES_FRAGMENT_SHADER,
      transparent: true,
      depthWrite: false,
      blending: THREE.AdditiveBlending,
    });
    materialsToDispose.push(nodeMat);

    const nodePoints = new THREE.Points(nodeGeo, nodeMat);
    nodePoints.renderOrder = 3;
    brainGroup.add(nodePoints);

    // Invisible hub hit targets for accurate click selection
    const hubHitGeo = new THREE.SphereGeometry(0.18, 8, 8);
    const hubHitMat = new THREE.MeshBasicMaterial({
      transparent: true,
      opacity: 0,
      depthWrite: false,
      colorWrite: false,
    });
    geometriesToDispose.push(hubHitGeo);
    materialsToDispose.push(hubHitMat);

    const hubHitMeshes: THREE.Mesh[] = [];
    hubIndices.forEach((nodeIdx) => {
      const n = nodes[nodeIdx];
      const hitMesh = new THREE.Mesh(hubHitGeo, hubHitMat);
      hitMesh.position.copy(n.pos);
      hitMesh.userData.lobe = n.lobe;
      brainGroup.add(hitMesh);
      hubHitMeshes.push(hitMesh);
    });

    // ------------------------------------------------------------------------
    // Layer 4: Real-Time Travelling Synaptic Photons (~110 photons * 3 points)
    // ------------------------------------------------------------------------
    interface TravellingPhoton {
      fromIdx: number;
      toIdx: number;
      prevFromIdx: number;
      t: number;
      speed: number;
    }

    const photonCount = 110;
    const pointsPerPhoton = 3;
    const photons: TravellingPhoton[] = [];

    for (let i = 0; i < photonCount; i++) {
      const edge = edges.length > 0 ? edges[Math.floor(rand() * edges.length)] : { a: 0, b: 0 };
      const forward = rand() > 0.5;
      const fromIdx = forward ? edge.a : edge.b;
      const toIdx = forward ? edge.b : edge.a;
      photons.push({
        fromIdx,
        toIdx,
        prevFromIdx: toIdx,
        t: rand(),
        speed: 1.05 + rand() * 1.15,
      });
    }

    const totalPhotonPts = photonCount * pointsPerPhoton;
    const photonPos = new Float32Array(totalPhotonPts * 3);
    const photonCol = new Float32Array(totalPhotonPts * 3);
    const photonSize = new Float32Array(totalPhotonPts);
    const photonAlpha = new Float32Array(totalPhotonPts);

    for (let i = 0; i < photonCount; i++) {
      const base = i * pointsPerPhoton;
      photonSize[base] = 11.5;
      photonSize[base + 1] = 8.0;
      photonSize[base + 2] = 5.4;

      photonAlpha[base] = 0.96;
      photonAlpha[base + 1] = 0.5;
      photonAlpha[base + 2] = 0.22;
    }

    const photonPosAttr = new THREE.BufferAttribute(photonPos, 3);
    photonPosAttr.setUsage(THREE.DynamicDrawUsage);
    const photonColAttr = new THREE.BufferAttribute(photonCol, 3);
    photonColAttr.setUsage(THREE.DynamicDrawUsage);

    const photonGeo = new THREE.BufferGeometry();
    photonGeo.setAttribute('position', photonPosAttr);
    photonGeo.setAttribute('aColor', photonColAttr);
    photonGeo.setAttribute('aSize', new THREE.BufferAttribute(photonSize, 1));
    photonGeo.setAttribute('aAlpha', new THREE.BufferAttribute(photonAlpha, 1));
    geometriesToDispose.push(photonGeo);

    const photonUniforms = {
      uPixelRatio: { value: pixelRatio },
    };

    const photonMat = new THREE.ShaderMaterial({
      uniforms: photonUniforms,
      vertexShader: PHOTONS_VERTEX_SHADER,
      fragmentShader: PHOTONS_FRAGMENT_SHADER,
      transparent: true,
      depthWrite: false,
      blending: THREE.AdditiveBlending,
    });
    materialsToDispose.push(photonMat);

    const photonPoints = new THREE.Points(photonGeo, photonMat);
    photonPoints.renderOrder = 4;
    photonPoints.frustumCulled = false;
    brainGroup.add(photonPoints);

    const syncPhotonBuffers = () => {
      for (let i = 0; i < photonCount; i++) {
        const p = photons[i];
        const a = nodes[p.fromIdx].pos;
        const b = nodes[p.toIdx].pos;
        const prev = nodes[p.prevFromIdx].pos;
        const cA = nodes[p.fromIdx].color;
        const cB = nodes[p.toIdx].color;

        for (let k = 0; k < pointsPerPhoton; k++) {
          const idx = i * pointsPerPhoton + k;
          const tTrail = p.t - k * 0.085;
          let px: number;
          let py: number;
          let pz: number;
          let mixT: number;

          if (tTrail >= 0) {
            px = lerp(a.x, b.x, tTrail);
            py = lerp(a.y, b.y, tTrail);
            pz = lerp(a.z, b.z, tTrail);
            mixT = tTrail;
          } else {
            const backT = Math.max(0, 1 + tTrail);
            px = lerp(prev.x, a.x, backT);
            py = lerp(prev.y, a.y, backT);
            pz = lerp(prev.z, a.z, backT);
            mixT = 0;
          }

          photonPos[idx * 3] = px;
          photonPos[idx * 3 + 1] = py;
          photonPos[idx * 3 + 2] = pz;

          photonCol[idx * 3] = lerp(cA.r, cB.r, mixT);
          photonCol[idx * 3 + 1] = lerp(cA.g, cB.g, mixT);
          photonCol[idx * 3 + 2] = lerp(cA.b, cB.b, mixT);
        }
      }
      photonPosAttr.needsUpdate = true;
      photonColAttr.needsUpdate = true;
    };
    syncPhotonBuffers();

    // ------------------------------------------------------------------------
    // Layer 5: Subtle Cosmic Depth Micro-Dust (~140 particles)
    // ------------------------------------------------------------------------
    const dustCount = 140;
    const dustPos = new Float32Array(dustCount * 3);
    const dustPhase = new Float32Array(dustCount);
    const dustSize = new Float32Array(dustCount);
    const dustCol = new Float32Array(dustCount * 3);
    const dustPalette = [PALETTE.cyan, PALETTE.blue, PALETTE.violet, PALETTE.magenta, PALETTE.gold];

    for (let i = 0; i < dustCount; i++) {
      const theta = rand() * Math.PI * 2;
      const phi = Math.acos(2 * rand() - 1);
      const radius = 1.55 + rand() * 1.55;

      dustPos[i * 3] = Math.sin(phi) * Math.cos(theta) * radius;
      dustPos[i * 3 + 1] = Math.cos(phi) * radius * 0.86;
      dustPos[i * 3 + 2] = Math.sin(phi) * Math.sin(theta) * radius;

      dustPhase[i] = rand() * Math.PI * 2;
      dustSize[i] = 3.8 + rand() * 5.8;

      const c = dustPalette[i % dustPalette.length];
      dustCol[i * 3] = c.r;
      dustCol[i * 3 + 1] = c.g;
      dustCol[i * 3 + 2] = c.b;
    }

    const dustGeo = new THREE.BufferGeometry();
    dustGeo.setAttribute('position', new THREE.BufferAttribute(dustPos, 3));
    dustGeo.setAttribute('aPhase', new THREE.BufferAttribute(dustPhase, 1));
    dustGeo.setAttribute('aSize', new THREE.BufferAttribute(dustSize, 1));
    dustGeo.setAttribute('aColor', new THREE.BufferAttribute(dustCol, 3));
    geometriesToDispose.push(dustGeo);

    const dustUniforms = {
      uTime: { value: 0 },
      uPixelRatio: { value: pixelRatio },
    };

    const dustMat = new THREE.ShaderMaterial({
      uniforms: dustUniforms,
      vertexShader: DUST_VERTEX_SHADER,
      fragmentShader: PHOTONS_FRAGMENT_SHADER,
      transparent: true,
      depthWrite: false,
      blending: THREE.AdditiveBlending,
    });
    materialsToDispose.push(dustMat);

    const dustPoints = new THREE.Points(dustGeo, dustMat);
    dustPoints.renderOrder = 0;
    brainGroup.add(dustPoints);

    // ------------------------------------------------------------------------
    // Wave Cascade State & ResizeObserver
    // ------------------------------------------------------------------------
    let hubCycleCursor = 0;
    let waveActive = false;
    let waveAge = 0;
    const waveDuration = 1.45;
    let nextWaveTimer = 0.25;

    const triggerWave = (lobeFilter: LobeId) => {
      if (hubIndices.length === 0) return;
      let chosenHubIdx = hubIndices[hubCycleCursor % hubIndices.length];

      if (lobeFilter !== 0) {
        const lobeHubs = hubIndices.filter((idx) => nodes[idx].lobe === lobeFilter);
        if (lobeHubs.length > 0) {
          chosenHubIdx = lobeHubs[hubCycleCursor % lobeHubs.length];
        }
      }
      hubCycleCursor++;

      const hub = nodes[chosenHubIdx];
      waveOriginUniform.value.copy(hub.pos);
      if (lobeFilter !== 0) {
        waveColorUniform.value.copy(LOBE_WAVE_COLORS[lobeFilter]);
      } else {
        waveColorUniform.value.copy(hub.color);
      }

      waveActive = true;
      waveAge = 0;
      waveRadiusUniform.value = 0;
      waveStrengthUniform.value = 0.15;
    };

    const updateSize = () => {
      const rect = container.getBoundingClientRect();
      const w = Math.max(200, Math.round(rect.width));
      const h = Math.max(200, Math.round(rect.height));
      renderer.setSize(w, h, false);
      camera.aspect = w / h;
      camera.updateProjectionMatrix();
    };
    updateSize();
    const ro = new ResizeObserver(updateSize);
    ro.observe(container);

    // ------------------------------------------------------------------------
    // Animation Loop
    // ------------------------------------------------------------------------
    let rafId = 0;
    let lastTime = performance.now();
    let simTime = 0;
    let smoothedHoverMix = 0;
    let latchedLobe = 0;
    const reducedMotionQuery = window.matchMedia('(prefers-reduced-motion: reduce)');
    const raycaster = new THREE.Raycaster();
    const ndcVec = new THREE.Vector2();
    const inverseGroupMat = new THREE.Matrix4();
    const localHitPoint = new THREE.Vector3();

    const animate = (now: number) => {
      rafId = requestAnimationFrame(animate);
      const dt = Math.min(0.05, Math.max(0.001, (now - lastTime) / 1000));
      lastTime = now;

      const isPaused = pausedRef.current || reducedMotionQuery.matches;
      if (!isPaused) {
        simTime += dt;
      }

      const targetLobe = activeLobeRef.current;
      if (targetLobe !== 0) {
        latchedLobe = targetLobe;
      }
      const targetMix = targetLobe !== 0 ? 1 : 0;
      smoothedHoverMix += (targetMix - smoothedHoverMix) * Math.min(1, dt * 8.5);
      if (smoothedHoverMix < 0.005 && targetLobe === 0) {
        latchedLobe = 0;
      }

      // Immediate wave trigger when activeLobe changes on card hover
      if (pendingLobeWaveRef.current !== 0) {
        const lobeToPulse = pendingLobeWaveRef.current;
        pendingLobeWaveRef.current = 0;
        triggerWave(lobeToPulse);
        nextWaveTimer = 1.8;
        if (isPaused) {
          waveRadiusUniform.value = 0.55;
          waveStrengthUniform.value = 0.72;
        }
      }

      // Periodic ~1.8s message-passing cascade & travelling photons
      if (!isPaused) {
        nextWaveTimer -= dt;
        if (nextWaveTimer <= 0) {
          triggerWave(activeLobeRef.current);
          nextWaveTimer = 1.8;
        }

        if (waveActive) {
          waveAge += dt;
          const progress = clamp01(waveAge / waveDuration);
          waveRadiusUniform.value = progress * 3.2;
          waveStrengthUniform.value = Math.pow(Math.sin(progress * Math.PI), 0.75);
          if (progress >= 1) {
            waveActive = false;
            waveStrengthUniform.value = 0;
          }
        }

        // Advance ~110 travelling photons along 3D edges
        for (let i = 0; i < photonCount; i++) {
          const p = photons[i];
          p.t += dt * p.speed;
          if (p.t >= 1) {
            p.t -= 1;
            const prevNode = p.fromIdx;
            const arrivedNode = p.toIdx;
            p.prevFromIdx = prevNode;
            p.fromIdx = arrivedNode;

            const adj = adjacency[arrivedNode];
            if (adj.length > 1) {
              // Avoid immediate U-turn whenever alternatives exist
              let nextIdx = adj[Math.floor(rand() * adj.length)];
              if (nextIdx === prevNode) {
                nextIdx = adj[(adj.indexOf(nextIdx) + 1) % adj.length];
              }
              p.toIdx = nextIdx;
            } else if (adj.length === 1) {
              p.toIdx = adj[0];
            }
          }
        }
        syncPhotonBuffers();
      }

      // Sync shader uniforms
      envelopeUniforms.uTime.value = simTime;
      envelopeUniforms.uActiveLobe.value = latchedLobe;
      envelopeUniforms.uHoverMix.value = smoothedHoverMix;

      nodeUniforms.uTime.value = simTime;
      nodeUniforms.uActiveLobe.value = latchedLobe;
      nodeUniforms.uHoverMix.value = smoothedHoverMix;

      edgeUniforms.uActiveLobe.value = latchedLobe;
      edgeUniforms.uHoverMix.value = smoothedHoverMix;

      dustUniforms.uTime.value = simTime;

      // Gentle floating breath + 360° pointer orbit + inertia + cursor parallax
      const pState = pointerStateRef.current;
      if (pState.isDragging) {
        const follow = Math.min(1, dt * 24);
        pState.orbitY += (pState.targetOrbitY - pState.orbitY) * follow;
        pState.orbitX += (pState.targetOrbitX - pState.orbitX) * follow;
      } else {
        if (!isPaused) {
          pState.orbitY += dt * 0.14;
        }
        pState.orbitY += pState.velY * dt;
        pState.orbitX = THREE.MathUtils.clamp(
          pState.orbitX + pState.velX * dt,
          -MAX_TILT_X,
          MAX_TILT_X,
        );
        const damp = Math.exp(-3.4 * dt);
        pState.velY *= damp;
        pState.velX *= damp;
      }

      const pLerp = Math.min(1, dt * 6);
      pState.parallaxY += (pState.hoverX * 0.11 - pState.parallaxY) * pLerp;
      pState.parallaxX += (-pState.hoverY * 0.08 - pState.parallaxX) * pLerp;

      brainGroup.position.y = 0.06 + (isPaused ? 0 : Math.sin(simTime * 0.75) * 0.035);
      brainGroup.rotation.y = pState.orbitY + pState.parallaxY;
      brainGroup.rotation.x = THREE.MathUtils.clamp(
        pState.orbitX + pState.parallaxX,
        -MAX_TILT_X - 0.08,
        MAX_TILT_X + 0.08,
      );

      // Process queued click raycast against hubs and brain envelope
      if (pState.pendingClickRaycast) {
        pState.pendingClickRaycast = false;
        brainGroup.updateMatrixWorld(true);
        ndcVec.set(pState.clickNdcX, pState.clickNdcY);
        raycaster.setFromCamera(ndcVec, camera);

        const hubHits = raycaster.intersectObjects(hubHitMeshes, false);
        if (hubHits.length > 0) {
          const hitLobe = hubHits[0].object.userData.lobe as LobeId | undefined;
          if (hitLobe && onSelectLobeRef.current) {
            onSelectLobeRef.current(hitLobe);
          }
        } else {
          const envHits = raycaster.intersectObjects(envelopeMeshes, false);
          if (envHits.length > 0 && onSelectLobeRef.current) {
            inverseGroupMat.copy(brainGroup.matrixWorld).invert();
            localHitPoint.copy(envHits[0].point).applyMatrix4(inverseGroupMat);
            onSelectLobeRef.current(classifyLobe(localHitPoint.x, localHitPoint.y));
          } else if (onSelectLobeRef.current && activeLobeRef.current !== 0) {
            onSelectLobeRef.current(activeLobeRef.current);
          }
        }
      }

      renderer.render(scene, camera);
    };

    rafId = requestAnimationFrame(animate);

    return () => {
      cancelAnimationFrame(rafId);
      ro.disconnect();
      geometriesToDispose.forEach((g) => g.dispose());
      materialsToDispose.forEach((m) => m.dispose());
      renderer.dispose();
      if (renderer.domElement.parentNode === container) {
        container.removeChild(renderer.domElement);
      }
    };
  }, [useFallback]);

  // Lightweight fallback tilt animation only when WebGL initialization fails
  useEffect(() => {
    if (!useFallback) return;
    let rafId = 0;
    let last = performance.now();

    const tick = (now: number) => {
      rafId = requestAnimationFrame(tick);
      const dt = Math.min(0.05, (now - last) / 1000);
      last = now;
      const pState = pointerStateRef.current;
      const targetY = pState.isDragging ? pState.targetOrbitY : pState.hoverX * 0.16;
      const targetX = pState.isDragging ? pState.targetOrbitX : -pState.hoverY * 0.12;
      pState.orbitY += (targetY - pState.orbitY) * Math.min(1, dt * 10);
      pState.orbitX += (targetX - pState.orbitX) * Math.min(1, dt * 10);

      if (fallbackInnerRef.current) {
        const degY = (pState.orbitY * 180) / Math.PI;
        const degX = (pState.orbitX * 180) / Math.PI;
        fallbackInnerRef.current.style.transform = `rotateX(${degX.toFixed(2)}deg) rotateY(${degY.toFixed(2)}deg)`;
      }
    };
    rafId = requestAnimationFrame(tick);
    return () => cancelAnimationFrame(rafId);
  }, [useFallback]);

  const handlePointerDown = (e: React.PointerEvent<HTMLDivElement>) => {
    e.currentTarget.setPointerCapture(e.pointerId);
    const p = pointerStateRef.current;
    p.isDragging = true;
    p.dragStartX = e.clientX;
    p.dragStartY = e.clientY;
    p.lastClientX = e.clientX;
    p.lastClientY = e.clientY;
    p.lastMoveTime = performance.now();
    p.targetOrbitX = p.orbitX;
    p.targetOrbitY = p.orbitY;
    p.velX = 0;
    p.velY = 0;
    p.travelDist = 0;
    setDragging(true);
  };

  const handlePointerMove = (e: React.PointerEvent<HTMLDivElement>) => {
    const rect = e.currentTarget.getBoundingClientRect();
    const nx = ((e.clientX - rect.left) / Math.max(1, rect.width)) * 2 - 1;
    const ny = -(((e.clientY - rect.top) / Math.max(1, rect.height)) * 2 - 1);

    const p = pointerStateRef.current;
    p.hoverX = Math.max(-1, Math.min(1, nx));
    p.hoverY = Math.max(-1, Math.min(1, ny));

    if (p.isDragging) {
      const now = performance.now();
      const dtMove = Math.max(0.004, (now - p.lastMoveTime) / 1000);
      const stepX = e.clientX - p.lastClientX;
      const stepY = e.clientY - p.lastClientY;

      const dYaw = stepX * 0.0075;
      const dPitch = stepY * 0.0062;

      p.targetOrbitY += dYaw;
      p.targetOrbitX = THREE.MathUtils.clamp(p.targetOrbitX + dPitch, -MAX_TILT_X, MAX_TILT_X);

      p.velY = p.velY * 0.45 + (dYaw / dtMove) * 0.55;
      p.velX = p.velX * 0.45 + (dPitch / dtMove) * 0.55;

      p.lastClientX = e.clientX;
      p.lastClientY = e.clientY;
      p.lastMoveTime = now;
      p.travelDist = Math.hypot(e.clientX - p.dragStartX, e.clientY - p.dragStartY);
    }
  };

  const handlePointerUp = (e: React.PointerEvent<HTMLDivElement>) => {
    if (e.currentTarget.hasPointerCapture(e.pointerId)) {
      e.currentTarget.releasePointerCapture(e.pointerId);
    }
    const p = pointerStateRef.current;
    const wasClick = p.travelDist < 6;
    p.isDragging = false;
    setDragging(false);

    if (performance.now() - p.lastMoveTime > 90) {
      p.velX = 0;
      p.velY = 0;
    } else {
      p.velY = THREE.MathUtils.clamp(p.velY, -8, 8);
      p.velX = THREE.MathUtils.clamp(p.velX, -5, 5);
    }

    if (wasClick) {
      const rect = e.currentTarget.getBoundingClientRect();
      p.clickNdcX = ((e.clientX - rect.left) / Math.max(1, rect.width)) * 2 - 1;
      p.clickNdcY = -(((e.clientY - rect.top) / Math.max(1, rect.height)) * 2 - 1);
      p.pendingClickRaycast = true;
    }
  };

  const handlePointerLeave = () => {
    const p = pointerStateRef.current;
    p.hoverX = 0;
    p.hoverY = 0;
    if (p.isDragging) {
      p.isDragging = false;
      setDragging(false);
    }
  };

  return (
    <div
      ref={containerRef}
      className={`cortex-canvas-frame ${dragging ? 'grabbing' : 'grabbable'}`}
      onPointerDown={handlePointerDown}
      onPointerMove={handlePointerMove}
      onPointerUp={handlePointerUp}
      onPointerCancel={handlePointerUp}
      onPointerLeave={handlePointerLeave}
      role="img"
      aria-label="Interactive 3D GNN Connectome Brain"
    >
      {useFallback && (
        <div className="cortex-fallback">
          <div ref={fallbackInnerRef} className="cortex-fallback-inner">
            <svg viewBox="-120 -120 240 240" width="100%" height="100%" aria-hidden="true">
              <defs>
                <radialGradient id="aion-fb-left" cx="35%" cy="40%" r="65%">
                  <stop offset="0%" stopColor="#5ef2ff" stopOpacity="0.45" />
                  <stop offset="65%" stopColor="#3da9ff" stopOpacity="0.22" />
                  <stop offset="100%" stopColor="#071022" stopOpacity="0.04" />
                </radialGradient>
                <radialGradient id="aion-fb-right" cx="65%" cy="45%" r="65%">
                  <stop offset="0%" stopColor="#b975ff" stopOpacity="0.45" />
                  <stop offset="65%" stopColor="#ff9e44" stopOpacity="0.28" />
                  <stop offset="100%" stopColor="#071022" stopOpacity="0.04" />
                </radialGradient>
              </defs>
              <path
                d="M-6,-72 C-52,-72 -84,-36 -82,10 C-80,48 -54,68 -14,66 C-6,65 -4,52 -4,30 L-4,-62 Z"
                fill="url(#aion-fb-left)"
                stroke="#5ef2ff"
                strokeOpacity="0.65"
                strokeWidth="1.2"
              />
              <path
                d="M6,-72 C52,-72 84,-36 82,10 C80,48 54,68 14,66 C6,65 4,52 4,30 L4,-62 Z"
                fill="url(#aion-fb-right)"
                stroke="#b975ff"
                strokeOpacity="0.65"
                strokeWidth="1.2"
              />
            </svg>
            {([1, 2, 3, 4] as const).map((lobe) => (
              <span
                key={lobe}
                className={`fallback-socket lobe-${lobe} ${activeLobe === lobe ? 'active' : ''}`}
              />
            ))}
          </div>
        </div>
      )}
    </div>
  );
}
