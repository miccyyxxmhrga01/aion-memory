import * as THREE from 'three';

// Blur bright regions at two smaller resolutions to keep the glow proportional
// to the brain. A transparent composite lets the HUD show through.
export function createGlow(renderer: THREE.WebGLRenderer) {
  const main = new THREE.WebGLRenderTarget(1, 1, { samples: 4 });
  const targets = Array.from({ length: 4 }, () => new THREE.WebGLRenderTarget(1, 1, { depthBuffer: false }));
  const [bright, near, dim, far] = targets;
  const camera = new THREE.OrthographicCamera(-1, 1, 1, -1, 0, 1);
  const plane = new THREE.PlaneGeometry(2, 2);
  const vertexShader = /* glsl */ `
    varying vec2 coord;
    void main() {
      coord = uv;
      gl_Position = vec4(position.xy,0.,1.);
    }`;
  const params = { depthTest: false, depthWrite: false, vertexShader };
  const blur = new THREE.ShaderMaterial({
    ...params,
    uniforms: {
      inputMap: { value: main.texture },
      stepSize: { value: new THREE.Vector2() },
      extract: { value: false },
    },
    fragmentShader: /* glsl */ `
      uniform sampler2D inputMap;
      uniform vec2 stepSize;
      uniform bool extract;
      varying vec2 coord;
      vec3 sampleLight(float offset) {
        vec3 c = texture2D(inputMap,coord+stepSize*offset).rgb;
        return extract ? c*smoothstep(.39,.98,max(max(c.r,c.b),c.g)) : c;
      }
      void main() {
        vec3 c = .227*sampleLight(0.);
        c += .3162*(sampleLight(-1.385)+sampleLight(1.385));
        c += .0703*(sampleLight(-3.231)+sampleLight(3.231));
        gl_FragColor=vec4(c,1.);
      }`,
  });
  const compose = new THREE.ShaderMaterial({
    ...params,
    uniforms: { baseTex: { value: main.texture }, nearTex: { value: near.texture }, farTex: { value: far.texture } },
    fragmentShader: /* glsl */ `
      varying vec2 coord;
      uniform sampler2D baseTex, nearTex, farTex;
      void main() {
        vec4 base = texture2D(baseTex,coord);
        vec3 aura = .40*texture2D(nearTex,coord).rgb+.63*texture2D(farTex,coord).rgb;
        gl_FragColor = vec4(base.rgb + aura, base.a);
      }`,
  });
  const quad = new THREE.Mesh(plane, blur);
  quad.frustumCulled = false;
  function pass(from: THREE.WebGLRenderTarget, to: THREE.WebGLRenderTarget, x: number, y: number) {
    blur.uniforms.inputMap.value = from.texture;
    blur.uniforms.extract.value = from === main;
    blur.uniforms.stepSize.value.set(x / to.width, y / to.height);
    renderer.setRenderTarget(to);
    renderer.render(quad, camera);
  }
  return {
    resize(pixels: number) {
      main.setSize(pixels, pixels);
      for (const target of targets) {
        const n = Math.max(1, Math.round(pixels / (target === bright || target === near ? 4 : 12)));
        target.setSize(n, n);
      }
    },
    render(scene: THREE.Scene, eye: THREE.Camera) {
      renderer.setRenderTarget(main);
      renderer.render(scene, eye);
      quad.material = blur;
      pass(main, bright, 1.1, 0);
      pass(bright, near, 0, 1.1);
      pass(near, dim, 1.35, 0);
      pass(dim, far, 0, 1.35);
      quad.material = compose;
      renderer.setRenderTarget(null);
      renderer.render(quad, camera);
    },
    dispose() {
      for (const resource of [main, ...targets, blur, compose, plane]) resource.dispose();
    },
  };
}
