import * as THREE from 'three';

export type BrainPart = 'Cortex' | 'Cerebellum' | 'Stem';
export type BrainMeshes = Record<BrainPart, THREE.BufferGeometry>;

export function signalState() {
  return {
    time: { value: 0 },
    scale: { value: 1 },
    focusPoint: { value: new THREE.Vector3() },
    impulse: { value: new THREE.Vector3(0, 0, 2) },
  };
}
type Signals = ReturnType<typeof signalState>;

// Light travels through the volume in local coordinates. Interaction uses
// projected coordinates, so a ripple always starts directly under the pointer.
const signals = /* glsl */ `
  uniform float time;
  uniform vec3 focusPoint, impulse;
  float activity(vec3 p, vec2 uv) {
    float d = length(p - vec3(-.81,.17,.27));
    float w = abs(fract(.44*d - .315*time)-.5);
    float j = abs(fract(.47*length(p-vec3(.65,-.26,-.33))-.233*time)-.5);
    float wave = .81*exp(-435.*w*w) + .67*exp(-510.*j*j);
    float near = distance(uv,focusPoint.xy);
    float flare = distance(uv,impulse.xy)-impulse.z*1.12;
    return wave + focusPoint.z*exp(-17.*near*near)*(1.48+.24*sin(26.*near-time*7.))
          + 2.1*exp(-245.*flare*flare)*(1.-smoothstep(.0,1.22,impulse.z));
  }
  vec3 pigment(vec3 p) {
    float t = p.x + .115*sin(5.*p.y+5.*p.z) - .45*p.y;
    vec3 c = mix(vec3(.033,.34,1.),vec3(.027,.79,1.),.5+.5*sin(6.*p.x-4.*p.z+5.*p.y));
    c = mix(c,vec3(.52,.18,1.),smoothstep(-.48,.25,t));
    c = mix(c,vec3(1.,.21,.51),smoothstep(.04,.64,t));
    return mix(c,vec3(1.,.44,.095),smoothstep(.34,.91,t));
  }
`;

const surfaceVertex = /* glsl */ `
  attribute float _groove;
  varying float groove;
  varying vec3 p, n, eye;
  varying vec2 uvScreen;
  void main() {
    groove = _groove;
    p = position;
    n = normalMatrix*normal;
    vec4 mv = modelViewMatrix*vec4(position,1.);
    eye = -mv.xyz;
    gl_Position = projectionMatrix*mv;
    uvScreen = gl_Position.xy/gl_Position.w;
  }
`;

const surfaceFragment = /* glsl */ `
  ${signals}
  varying float groove;
  varying vec3 p, n, eye;
  varying vec2 uvScreen;
  float gaussian(float x) { return exp(-x*x); }
  void main() {
    vec3 N = normalize(n), V = normalize(eye);
    float rim = clamp(1.-dot(V,N),0.,1.);
    float flash = activity(p,uvScreen);
    vec3 hue = pigment(p);
    float light = max(0.,dot(N, normalize(vec3(-.54,.81,.22))));
    float reflectance = max(0.,dot(N,normalize(V+vec3(-.81,.52,.12))));
    float haze = .5+.5*sin(p.x*18.+2.1*sin(p.z*13.+p.y*18.));
    float edge = .78*pow(rim,3.8)+.22*rim;
    float shine = .073 + .062*haze + .087*light + edge + .24*pow(reflectance,16.);
    float fade = 1.;
    #ifdef Cortex
      shine *= (.82 + .25*flash)*(1.-.74*groove);
      shine += .08*gaussian((groove-.45)*8.);
    #endif
    #ifdef Cerebellum
      hue = mix(vec3(.35,.28,1.),vec3(1.,.54,.24),smoothstep(.38,.9,p.x));
      shine *= .65;
      float fold = p.y-.052*p.x+.013*sin(13.*p.z+4.*p.x)+.007*cos(24.*p.x);
      float contour = .5+.5*cos(fold*232.);
      shine += pow(contour,5.)*(.37+.34*rim+.17*flash);
    #endif
    #ifdef Stem
      hue = mix(vec3(.49,.2,1.),vec3(1.,.48,.17),smoothstep(-1.,-.32,p.y));
      shine = .15+.48*edge+.48*groove + .34*pow(reflectance,14.) + flash*.19;
      fade = smoothstep(-1.08,-.938,p.y);
    #endif
    vec3 base = vec3(.011,.033,.102) + hue*shine;
    base += (.11*pow(reflectance,25.)+.24*pow(rim,7.)) * vec3(.64,.86,1.);
    gl_FragColor = vec4(base*fade,fade);
  }
`;

const sparkVertex = /* glsl */ `
  ${signals}
  uniform float scale;
  attribute vec3 tint, direction;
  attribute vec2 spark;
  varying vec3 energy;
  varying float diameter, phase;
  void main() {
    vec4 mv = modelViewMatrix*vec4(position,1.);
    gl_Position = projectionMatrix*mv;
    float lit = activity(position,gl_Position.xy/gl_Position.w);
    float face = dot(normalize(-mv.xyz),normalize(normalMatrix*direction));
    float visible = .034+.966*smoothstep(-.49,.09,face);
    diameter = spark.x;
    phase = spark.y;
    float flicker = .5+.5*sin(3.6*time+phase*62.);
    float fire = .65+.26*flicker+.73*lit;
    if (diameter>22.) fire += .27+.31*pow(flicker,6.);
    energy = tint*fire*visible;
    gl_PointSize = max(1.,diameter*scale*(.90+.065*flicker+.16*lit)*4.55/(-mv.z));
  }
`;
const sparkFragment = /* glsl */ `
  varying vec3 energy;
  varying float diameter, phase;
  void main() {
    vec2 q = gl_PointCoord*2.-1.;
    float r = length(q);
    if(r>1.) discard;
    float l = exp(-4.9*r*r);
    if(diameter>5.) l = exp(-28.*r*r)+.35*exp(-3.9*r);
    if(diameter>22.) {
      float a = phase*1.65;
      vec2 u = abs(mat2(cos(a),sin(a),-sin(a),cos(a))*q);
      float ray = exp(-min(u.x,u.y)*74.)*pow(1.-r,1.85);
      float halo = .48*exp(-4.6*r)+.46*exp(-37.*r*r);
      float core = 1.-smoothstep(.093,.16,r);
      vec3 color = energy*(halo+ray*.82+core*1.38);
      color += vec3(length(energy)*(.87*exp(-325.*r*r)+.19*exp(-62.*abs(r-.15))));
      gl_FragColor = vec4(color,0.);
    } else {
      gl_FragColor = vec4(energy*l,0.);
    }
  }
`;

const fiberVertex = /* glsl */ `
  ${signals}
  attribute vec3 tint, direction;
  attribute vec3 strand;
  varying vec3 signal, energy;
  void main() {
    vec4 mv = modelViewMatrix*vec4(position,1.);
    gl_Position = projectionMatrix*mv;
    float facing = dot(normalize(normalMatrix*direction), normalize(-mv.xyz));
    float lit = activity(position,gl_Position.xy/gl_Position.w);
    float depth = .07 + .93*smoothstep(-.62,.13,facing);
    energy = tint*depth*(.93+.99*lit);
    signal = strand;
  }
`;

const fiberFragment = /* glsl */ `
  varying vec3 signal, energy;
  uniform float time;
  void main() {
    float progress = fract(time*(.43+.49*signal.y)+signal.y*53.) * 2.4 - .55;
    float d = progress - signal.x;
    float photon = .96*exp(-345.*d*d)+.29*exp(-40.*d*d);
    gl_FragColor = vec4(energy*signal.z*(1.+photon*4.7),0.);
  }
`;

type Node = {
  p: THREE.Vector3;
  normal: THREE.Vector3;
  tint: THREE.Vector3;
  phase: number;
};

const colors = [
  [0.04, .68, 1], [.14, .31, 1], [.68, .17, 1], [1, .22, .51], [1, .44, .094], [.06, .91, 1],
].map(([r,g,b]) => new THREE.Vector3(r,g,b));

function network(meshes: BrainMeshes, uniforms: Signals) {
  // Seed once so the same nodes can be followed through every rotation.
  let seed = 109;
  function random() {
    seed = (Math.imul(1664525, seed) + 1013904223) >>> 0;
    return seed / 4294967296;
  }
  const positions: number[] = [], normals: number[] = [], tints: number[] = [], sizes: number[] = [];
  const links: number[] = [], directions: number[] = [], shades: number[] = [], strands: number[] = [];

  function point(node: Node, diameter: number) {
    node.p.toArray(positions, positions.length);
    node.normal.toArray(normals, normals.length);
    node.tint.toArray(tints, tints.length);
    sizes.push(diameter, node.phase);
  }

  function sample(part: BrainPart, lift: number): Node {
    const vertices = meshes[part].getAttribute('position');
    const p = new THREE.Vector3().fromBufferAttribute(vertices, Math.floor(random()*vertices.count));
    const normal = p.clone();
    if (part === 'Cortex') normal.y -= .22;
    if (part === 'Cerebellum') normal.sub(new THREE.Vector3(.515,-.403,0));
    if (part === 'Stem') normal.set(p.x-.06+.26*p.y, 0, p.z);
    normal.normalize();
    p.addScaledVector(normal,lift);
    const hue = p.x-.33*p.y+.55*(random()-.5);
    let index = hue > .31 ? 4 : hue > -.04 ? 2 : hue > -.31 ? 1 : 0;
    if (random()<.54) index = Math.floor(random()*colors.length);
    return { p, normal, tint: colors[index], phase: random() };
  }

  // A curved axon shares its pulse time and color interpolation across segments.
  function link(a: Node, b: Node, strength: number, lift: number, count: number) {
    const phase = random();
    const normal = new THREE.Vector3(), tint = new THREE.Vector3(), p = new THREE.Vector3();
    for (let k=0; k<=count; k++) {
      const u = k/count;
      normal.lerpVectors(a.normal,b.normal,u);
      p.lerpVectors(a.p,b.p,u).addScaledVector(normal,lift*4*u*(1-u));
      tint.lerpVectors(a.tint,b.tint,u);
      for (let i=0; i<(k===0 || k===count ? 1 : 2); i++) {
        p.toArray(links,links.length);
        normal.toArray(directions,directions.length);
        tint.toArray(shades,shades.length);
        strands.push(u,phase,strength);
      }
    }
  }

  const hubs: Node[] = [];
  for (let tries=0; tries<1500 && hubs.length<127; tries++) {
    const node = sample('Cortex',.008+random()*.019);
    if (hubs.some((a) => a.p.distanceToSquared(node.p)<.037)) continue;
    if (node.phase>.76) node.tint = colors[4];
    point(node, 36+45*Math.pow(random(),1.95));
    hubs.push(node);
  }
  const nodes = [...hubs];
  for (let i=0; i<595; i++) {
    const node = sample('Cortex',.01+random()*.037);
    nodes.push(node);
    point(node, 5+random()*12);
  }
  for (let i=0; i<nodes.length; i++) {
    const a = nodes[i];
    for (let j=i+1; j<nodes.length; j++) {
      const b = nodes[j];
      const d = a.p.distanceToSquared(b.p);
      if (d<.002) continue;
      if (j<hubs.length && d<.235) link(a,b,.235+random()*.15,.04*random(),6);
      else if (d<.058 && random()<.72) link(a,b,.045+random()*.084,.015*random(),2);
    }
  }
  for (let i=0; i<14800; i++) {
    const part = i<11800 ? 'Cortex' : i<13800 ? 'Cerebellum' : 'Stem';
    const node = sample(part,random()**3*.044);
    if (node.p.y>-1.01) point(node,1.4+random()**3*3.8);
  }

  // Thin bundles wrap over the back of the brain and converge in the stem.
  for (let i=0; i<76; i++) {
    const angle = random()*Math.PI*2;
    const hue = colors[i%6];
    let previous: Node | undefined;
    for (let k=0;k<=26;k++) {
      const t = k/26, r = .048+(1-t)**1.9*(.28+random()*.014);
      const normal = new THREE.Vector3(Math.cos(angle+.85*t),0,Math.sin(angle+.85*t));
      const p = new THREE.Vector3(.065+.248*t*t*(3-2*t),-.147-.848*t,0).addScaledVector(normal,r);
      const node = { p, normal, tint: hue, phase: random() };
      if (previous) link(previous,node,.085*(1-t**4),0,1);
      previous = node;
    }
  }

  const additive = {
    transparent: true, depthWrite: false, depthTest: false, premultipliedAlpha: true,
    blending: THREE.AdditiveBlending, uniforms,
  };
  const stars = new THREE.BufferGeometry();
  stars.setAttribute('position',new THREE.Float32BufferAttribute(positions,3));
  stars.setAttribute('direction',new THREE.Float32BufferAttribute(normals,3));
  stars.setAttribute('tint',new THREE.Float32BufferAttribute(tints,3));
  stars.setAttribute('spark',new THREE.Float32BufferAttribute(sizes,2));
  const fibers = new THREE.BufferGeometry();
  fibers.setAttribute('position',new THREE.Float32BufferAttribute(links,3));
  fibers.setAttribute('direction',new THREE.Float32BufferAttribute(directions,3));
  fibers.setAttribute('tint',new THREE.Float32BufferAttribute(shades,3));
  fibers.setAttribute('strand',new THREE.Float32BufferAttribute(strands,3));
  return [
    new THREE.LineSegments(fibers, new THREE.ShaderMaterial({
      ...additive, vertexShader: fiberVertex, fragmentShader: fiberFragment,
    })),
    new THREE.Points(stars, new THREE.ShaderMaterial({
      ...additive, vertexShader: sparkVertex, fragmentShader: sparkFragment,
    })),
  ];
}

export function makeSculpture(meshes: BrainMeshes, uniforms: Signals) {
  const group = new THREE.Group();
  for (const [part, geometry] of Object.entries(meshes)) {
    geometry.computeVertexNormals();
    group.add(new THREE.Mesh(geometry,new THREE.ShaderMaterial({
      defines: { [part]: 1 }, uniforms,
      vertexShader: surfaceVertex, fragmentShader: surfaceFragment,
    })));
  }
  group.add(...network(meshes,uniforms));
  return group;
}
