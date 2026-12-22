import { CatmullRomCurve3, Vector3 } from 'three';
import { addRoots, peripheralFibers } from './nerveStrands';

export type Region = 'brain' | 'spine' | 'nerve';
export type Thread = {
  region: Region;
  color: number;
  weight: number;
  points: Vector3[];
  fibers: Vector3[][];
};
type Profile = [number, number][];
export type AddThread = (region: Region, color: number, weight: number, path: Vector3[]) => void;

// The profile is drawn in a 700 × 910 space. Each fold wraps around one
// hemisphere. The transverse arcs connect both sides over the crown.
const folds: [number, Profile][] = [
  [0, [[32,267],[25,224],[42,180],[70,140],[115,103],[157,87],[205,59],[247,58]]],
  [1, [[247,58],[289,40],[331,43],[368,31],[411,37],[453,47],[494,67]]],
  [2, [[494,67],[539,78],[585,110],[619,154],[637,190]]],
  [3, [[637,190],[663,231],[671,276],[657,310],[632,350],[586,367],[533,362]]],
  [4, [[533,362],[490,382],[442,380],[408,392],[360,400]]],
  [5, [[360,400],[313,420],[261,411],[232,388],[221,356],[233,314],[274,272],[318,256]]],
  [0, [[233,314],[198,299],[146,312],[108,301],[67,300],[32,267]]],
  [0, [[42,180],[97,166],[130,132],[179,134],[209,114],[205,59]]],
  [0, [[32,267],[82,232],[121,244],[160,225],[184,193],[222,195],[246,178]]],
  [1, [[97,166],[128,195],[160,225],[173,272],[198,299]]],
  [0, [[108,301],[121,244],[109,215],[128,195]]],
  [1, [[247,58],[264,99],[246,138],[246,178],[273,207],[274,272]]],
  [1, [[179,134],[184,193],[209,223],[244,231],[274,272]]],
  [1, [[331,43],[313,87],[327,130],[306,169],[319,210],[318,256]]],
  [1, [[209,114],[264,99],[313,87],[363,103],[400,88],[411,37]]],
  [2, [[494,67],[449,104],[415,146],[425,187],[386,217],[353,253],[318,256]]],
  [1, [[246,138],[306,169],[367,154],[415,146]]],
  [1, [[363,103],[367,154],[352,183],[386,217]]],
  [2, [[539,78],[532,134],[502,159],[473,182],[474,227],[448,263]]],
  [2, [[449,104],[483,125],[532,134],[566,168],[619,154]]],
  [3, [[637,190],[588,213],[554,201],[520,227],[474,227],[425,187]]],
  [3, [[671,276],[627,288],[582,264],[546,286],[505,266],[448,263]]],
  [3, [[566,168],[554,201],[582,264],[588,319],[632,350]]],
  [3, [[533,362],[524,324],[546,286],[520,227]]],
  [5, [[233,314],[286,318],[339,295],[385,301],[448,263],[470,323],[524,324]]],
  [5, [[261,411],[288,371],[286,318],[318,256]]],
  [5, [[313,420],[350,362],[339,295],[353,253]]],
  [5, [[221,356],[288,371],[350,362],[401,346],[470,323],[490,382]]],
  [4, [[408,392],[401,346],[385,301],[353,253]]],
];
const cerebellum: Profile[] = [
  [[376,390],[419,372],[471,363],[536,362],[583,383],[600,422],[586,460],[549,487],[501,493],[452,479],[416,445],[376,390]],
  [[376,390],[437,411],[499,400],[552,395],[600,422]],
  [[416,445],[463,436],[525,442],[569,433],[600,422]],
  [[452,479],[507,464],[549,487]],
  [[471,363],[499,400],[525,442],[507,464]],
  [[536,362],[552,395],[569,433],[586,460]],
];

export function makeSculpture() {
  const threads: Thread[] = [];
  // Seeded so the finer filaments stay in place as the camera turns.
  let seed = 3357;
  const noise = () => ((seed = seed * 16807 % 2147483647) / 2147483647 - .5);
  const add: AddThread = (region, color, weight, path) => {
    const points = new CatmullRomCurve3(path).getPoints((path.length - 1) * 7);
    for (const p of points) {
      if (region === 'brain') {
        p.x = 318 + (p.x - 350) * .565;
        p.y = 29 + p.y * .615;
        p.z *= .59;
      }
      p.x -= 350;
      p.y -= 455;
    }
    const fibers = weave(points, region, noise);
    if (region === 'nerve') fibers.push(...peripheralFibers(points));
    threads.push({ region, color, weight, points, fibers });
  };
  function depth(x: number, y: number, lower: boolean) {
    const r = lower ? ((x - 493) / 117) ** 2 + ((y - 424) / 68) ** 2
      : ((x - 350) / 325) ** 2 + ((y - 225) / 196) ** 2;
    return 26 + (lower ? 118 : 192) * Math.sqrt(Math.max(0, 1 - r));
  }
  for (const side of [1, -1]) {
    folds.forEach(([color, profile], i) => {
      const path = profile.map(([x, y]) => new Vector3(x, y, side * depth(x, y, false)));
      add('brain', i === 2 || i === 19 ? 3 : color, i < 7 ? 1.24 : .9, path);
    });
    for (const [i, profile] of cerebellum.entries()) {
      add('brain', i === 3 ? 5 : 4, .95, profile.map(([x, y]) => new Vector3(x, y, side * depth(x, y, true))));
    }
    // The short transverse fibers feed a denser, green central bundle.
    add('brain', 6, .9, [[238,316],[285,292],[333,297],[409,266]].map(
      ([x, y]) => new Vector3(x,y,side * depth(x,y,false))));
    add('brain', 4, .8, [[118,353],[152,390],[196,402],[240,382],[289,368]].map(
      ([x, y]) => new Vector3(x,y,side * depth(x,y,false))));
  }
  // Rounded sections maintain a readable silhouette viewed end-on.
  for (const [x, y, color] of [[70,140,0],[157,87,0],[247,58,0],[331,43,1],[411,37,1],[494,67,2],[585,110,3],[637,190,3]]) {
    const z = depth(x, y + 100, false);
    const ridge = Array.from({ length: 13 }, (_, i) => {
      const a = (i - 6) * Math.PI / 12;
      return new Vector3(x + 8 * Math.cos(3 * a), y + 106 * (1 - Math.cos(a)) + 14 * Math.exp(-a*a*12), z * Math.sin(a));
    });
    add('brain', color, .64, ridge);
  }
  addRoots(add);
  return threads;
}

// Each fiber is a continuous path in model space. Vary its phase and depth
// once at construction so adjacent strands fan out, cross and rejoin.
function weave(points: Vector3[], region: Region, noise: () => number) {
  const cord = region === 'spine';
  const nerve = region === 'nerve';
  const count = nerve ? 9 : cord ? 10 : 12;
  const last = points.length - 1;
  const steps = Math.ceil(last / 2);
  return Array.from({ length: count }, (_, j) => {
    const offset = j * 2.399963 + (cord ? 0 : noise());
    const twist = ((nerve ? 0.14 : 0.26) + noise() * 0.2) * (j % 2 ? -1 : 1);
    const radius = (0.27 + 0.73 * j / count) * (nerve ? 30 : cord ? 14 : 27);
    return Array.from({ length: steps + 1 }, (_, k) => {
      const t = k / steps;
      const index = Math.round(t * last);
      const p = points[index];
      // Use height for the cord so adjacent color segments meet exactly.
      const phase = cord ? p.y * (0.026 + j * 0.004) : index * twist;
      const a = phase + offset;
      const spread = cord ? Math.min(1, (455 - p.y) / 104)
        : nerve ? Math.sqrt(t) : 0.45 + 0.55 * Math.sin(t * Math.PI);
      const r = radius * spread * (1 + 0.23 * Math.sin(phase * 2.2 + offset));
      return new Vector3(
        p.x + r * (Math.cos(a) + 0.26 * Math.sin(2.4 * a)),
        p.y + (cord ? Math.max(0, p.y - 386) * 0.13 * Math.cos(offset)
          : r * (Math.sin(0.79 * phase + offset) + 0.18 * Math.sin(a * 2.9))),
        p.z + r * Math.sin(a),
      );
    });
  });
}
