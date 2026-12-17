import { memo, useEffect, useRef } from 'react';

function arc(r: number, start: number, end: number) {
  const xy = (a: number) => {
    const rad = a * Math.PI / 180;
    return `${r * Math.cos(rad)} ${r * Math.sin(rad)}`;
  };
  return `M${xy(start)} A${r} ${r} 0 ${end-start>180 ? 1 : 0} 1 ${xy(end)}`;
}

// All of the ticks in a scale share a single path, including the major divisions.
function ticks(r: number, count: number, start: number, sweep: number, long: number, short: number) {
  return Array.from({ length: count }, (_, i) => {
    const t = (start + sweep*i/count) * Math.PI/180;
    const c = Math.cos(t), s = Math.sin(t);
    const d = i%5 === 0 ? long : short;
    return `M${r*c} ${r*s}l${d*c} ${d*s}`;
  }).join('');
}

const scales = ticks(455, 240, 0, 360, 13, 5);
const rim = ticks(432, 90, 0, 360, 6, 3);
const wingScale = ticks(502, 55, -27, 55, 10, 4);

function Wing() {
  const wave = Array.from({ length: 57 }, (_, i) => {
    const energy = Math.pow(Math.sin(i / 56 * Math.PI), 2);
    const h = 2+energy*(5+16*Math.sin(i*.41)**4+28*Math.cos(i*.76)**8);
    return `M${577+i*4.4},${-h}v${2*h}`;
  }).join('');
  return (
    <g>
      <path d={wingScale} strokeWidth="1.6" opacity=".43"/>
      <path d={arc(497,-31,31)} opacity=".52"/>
      <path d={arc(517,-16,16)} strokeWidth="2" opacity=".72"/>
      <path d={arc(520,-9,9)} strokeWidth="6" opacity=".2"/>
      <path d="M504 0H916 M518 -78h41l23 -23h235 M518 78h41l23 23h235" opacity=".32" />
      <path d="M540 -78h19l23 -23h54 M540 78h19l23 23h54" strokeWidth="1.7" opacity=".65"/>
      <path d="M529 0l8 -5v10Z" fill="currentColor"/>
      <path d="M550 0h24M550 -6h6M550 6h6" opacity=".88"/>
      <path d={wave} strokeWidth="2.2" opacity=".54" className="hud-wave" />
      <path d="M599 -114h56M599 114h56" strokeDasharray="2 5" strokeWidth="5" opacity=".42" />
      <circle cx="582" cy="-101" r="3" fill="currentColor" />
      <circle cx="582" cy="101" r="3" fill="currentColor" />
      <circle cx="548" r="3" className="hud-hot" />
      <path d="M796 -101h80 M796 101h80" strokeDasharray="2 7" strokeWidth="2"/>
    </g>
  );
}

export const OrbitHud = memo(function OrbitHud() {
  const tracker = useRef<SVGGElement>(null);
  useEffect(() => {
    const pointer = tracker.current;
    const parent = pointer?.closest('.cortex-art');
    if (!parent || !pointer) return;
    let rotation = 0;
    function aim(event: Event) {
      if (!(event instanceof PointerEvent) || !parent || !pointer) return;
      const box = parent.getBoundingClientRect();
      const dx = event.clientX - box.x - box.width/2;
      const dy = event.clientY - box.y - box.height/2;
      if (dx*dx + dy*dy < 90) return;
      const angle = Math.atan2(dy, dx);
      // Use the shortest angular distance, including across the -π/π seam.
      const delta = angle - rotation;
      rotation += Math.atan2(Math.sin(delta), Math.cos(delta));
      pointer.style.transform = `rotate(${rotation}rad)`;
    }
    parent.addEventListener('pointermove', aim);
    parent.addEventListener('pointerdown', aim);
    return () => {
      parent.removeEventListener('pointermove', aim);
      parent.removeEventListener('pointerdown', aim);
    };
  }, []);

  return (
    <svg className="orbit-hud" aria-hidden="true" viewBox="-500 -500 1000 1000" fill="none" stroke="currentColor">
      <defs>
        <linearGradient id="hud-ice" gradientUnits="userSpaceOnUse" x1="-450" y1="-400" x2="440" y2="360">
          <stop stopColor="#4fe8ff"/><stop offset=".53" stopColor="#3283fc"/><stop offset="1" stopColor="#78f5ff"/>
        </linearGradient>
      </defs>
      <g className="hud-wings">
        <Wing />
        <g transform="scale(-1,1)"><Wing /></g>
      </g>
      <circle r="475" opacity=".15" />
      <circle r="449" strokeWidth="1.3" opacity=".44" />
      <circle r="417" strokeDasharray="2 6" opacity=".39" />
      <path d={scales} strokeWidth="1.5" opacity=".66" />
      <path d={rim} opacity=".43" />
      <g className="hud-rings" stroke="url(#hud-ice)">
        {[0,90,180,270].map((deg) => (
          <g transform={`rotate(${deg})`} key={deg}>
            <path d={arc(483, -23, 27)} strokeWidth="2.7" opacity=".67"/>
            <path d={arc(483, -20, -9)} strokeWidth="6.5" />
            <path d={arc(475, 28, 63)} strokeDasharray="1.5 4" strokeWidth="6" opacity=".67"/>
            <path d={arc(430, 25, 56)} strokeWidth="3" opacity=".72"/>
            <circle cx="483" r="3.4" fill="#abfaff" className="hud-beacon"/>
          </g>
        ))}
      </g>
      <g className="hud-sweep">
        {[0,120,240].map((deg) => (
          <g transform={`rotate(${deg})`} key={deg}>
            <path d={arc(441,-52,41)} strokeWidth="1.4" opacity=".42"/>
            <path d={arc(441,-21,9)} strokeWidth="5" opacity=".61" />
            <path d={arc(441,10,24)} strokeWidth="5" strokeDasharray="3 4" opacity=".49"/>
            <path d={arc(441,36,41)} strokeWidth="4" className="hud-hot" />
          </g>
        ))}
      </g>
      {[0,90,180,270].map((deg) => (
        <g transform={`rotate(${deg})`} key={deg}>
          <path d="M417 0h20 M446 0h29" opacity=".94" strokeWidth="2" />
          <path d="M469 -6l-7 6 7 6 7 -6z" fill="#06152d" strokeWidth="1.8" />
          <path d="M418 0l9 -4v8z" fill="#a3faff" />
        </g>
      ))}
      <g className="hud-tracker" ref={tracker}>
        <path d={arc(423,-13,13)} strokeWidth="3.4" stroke="#9bffff"/>
        <path d={arc(424,-8,8)} strokeWidth="11" opacity=".34"/>
        <circle cx="422" r="6.2" className="hud-hot"/>
        <path d="M401 0h-23M408 -5l-6 5 6 5" strokeWidth="1.9"/>
      </g>
    </svg>
  );
});
