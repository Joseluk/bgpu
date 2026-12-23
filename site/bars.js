// Fills the bars with dithered blood that flows. Without this script they are plain red. `tools/ink.py` draws the same.
const clamp = (x) => Math.min(1, Math.max(0, x));

const lattice = (x, y, seed) => {
  let h = Math.imul(x, 374761393) + Math.imul(y, 668265263) + Math.imul(seed, 2246822519);
  h = Math.imul(h ^ (h >>> 13), 1274126177);
  return ((h ^ (h >>> 16)) & 0xffff) / 65535;
};
const noise = (x, y, seed) => {
  const i = Math.floor(x), j = Math.floor(y);
  let u = x - i, v = y - j;
  u = u * u * (3 - 2 * u);
  v = v * v * (3 - 2 * v);
  const top = lattice(i, j, seed) * (1 - u) + lattice(i + 1, j, seed) * u;
  return top * (1 - v) + (lattice(i, j + 1, seed) * (1 - u) + lattice(i + 1, j + 1, seed) * u) * v;
};
const layered = (x, y, seed) => 0.55 * noise(x, y, seed) + 0.3 * noise(x * 2.1 + 9, y * 2.1, seed + 1) + 0.15 * noise(x * 4.3, y * 4.3 + 5, seed + 2);

// Two waves, each bent by noise, that thicken where they meet.
const density = (x, y, seed, t) => {
  const u = x / 29 + seed * 3.7, v = y / 13.5 + seed * 1.9;
  const across = Math.sin(u * 2.1 - t * 1.1 + layered(u - t * 0.35, v, seed) * 3.7);
  const down = Math.sin(v * 2.8 + t * 0.85 + layered(u * 1.2, v * 1.2 + t * 0.25, seed + 4) * 3.1);
  return 0.44 + 0.62 * (0.5 + 0.5 * across * down) ** 1.3;
};
// Interleaved gradient noise (Jimenez, 2014).
const threshold = (x, y) => (52.9829189 * ((0.06711056 * x + 0.00583715 * y) % 1)) % 1;

const HEIGHT = 12;
const RED = 0xff3a1fdc;
const bars = [...document.querySelectorAll(".fill")].map((fill, i) => {
  const canvas = document.createElement("canvas");
  canvas.height = HEIGHT;
  fill.append(canvas);
  fill.classList.add("inked");
  return { fill, canvas, seed: (i % 8) + 1, isSeen: true };
});

const draw = (bar, t) => {
  const width = Math.max(1, Math.round(bar.fill.clientWidth));
  if (bar.canvas.width !== width) bar.canvas.width = width;
  const context = bar.canvas.getContext("2d");
  const image = context.createImageData(width, HEIGHT);
  const pixels = new Uint32Array(image.data.buffer);
  for (let x = 0; x < width; x += 2) {
    const tip = 0.28 * clamp((x / width - 0.7) / 0.3);
    for (let y = 0; y < HEIGHT; y += 2) {
      // The ink changes slowly: one sample does for four cells.
      const ink = density(x, y, bar.seed, t) + tip;
      for (let k = 0; k < 4; k++) {
        const px = x + (k & 1), py = y + (k >> 1);
        if (px < width && ink > threshold(px, py)) pixels[py * width + px] = RED;
      }
    }
  }
  context.putImageData(image, 0, 0);
};

const isStill = matchMedia("(prefers-reduced-motion: reduce)");
let last = -1000;
const step = (now) => {
  if (now - last > 80) {
    last = now;
    for (const bar of bars) if (bar.isSeen) draw(bar, now / 1250);
  }
  if (!isStill.matches) requestAnimationFrame(step);
};
const seen = new IntersectionObserver((entries) => {
  for (const e of entries) bars.find((b) => b.fill === e.target).isSeen = e.isIntersecting;
});
for (const bar of bars) seen.observe(bar.fill);
isStill.addEventListener("change", () => requestAnimationFrame(step));
addEventListener("resize", () => { for (const bar of bars) draw(bar, last / 1250); });
requestAnimationFrame(step);
