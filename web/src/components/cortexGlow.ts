// Anterior, crown, parietal, posterior, cerebellum, temporal, cord, roots.
const palettes = {
  spectrum: ['#d5ff37', '#fff044', '#ffa93c', '#ff3943', '#ff6b44', '#adff38', '#3dffb4', '#ff3649'],
  rose: ['#9a89ff', '#ca80fd', '#f982eb', '#ff749a', '#ffc08c', '#83c8ff', '#ffb2df', '#c291fe'],
  ocean: ['#80fff0', '#66daff', '#5795ff', '#977aff', '#81afff', '#57ffcf', '#82f6ff', '#6d9cff'],
  amber: ['#ffdf84', '#fff091', '#ffb24f', '#ff7156', '#f79676', '#ffc78d', '#ffe6a0', '#ff9750'],
};
export type BrainPalette = keyof typeof palettes;
export function colorsFor(name: BrainPalette) {
  return Array.isArray(palettes[name]) ? palettes[name] : palettes.spectrum;
}

// Re-stroke one path to give thin fibers a soft aura without a per-path blur.
export function stroke(ctx: CanvasRenderingContext2D, color: string, width: number, intensity: number) {
  ctx.strokeStyle = color;
  ctx.globalAlpha = intensity * 0.09;
  ctx.lineWidth = width * 3;
  ctx.stroke();
  ctx.globalAlpha = Math.min(1, intensity);
  ctx.lineWidth = width;
  ctx.stroke();
}
