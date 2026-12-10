"use strict";

// ASCII Bloom — Wallpaper Engine (web) port of asciimagnolia.
// Fluid, jelly, zoom, palette and glyphs match the desktop app; settings come
// from project.json (Wallpaper Engine properties) instead of ImGui.

const canvas = document.getElementById("c");
const ctx = canvas.getContext("2d", { alpha: false });
const video = document.getElementById("vid");

const DT = 1 / 60;

// fluid constants (src/fluid.rs)
const VORT = 16.0, BUOY = 6.0, DIFF = 0.8, DECAY = 0.990, FADE = 0.0010;
const DMAX = 1.8, EMIT = 22.0, DAMP = 0.995, COUPLE = 0.9;
const PROJ_ITERS = 14, DIFF_ITERS = 6;

// jelly constants (src/jelly.rs)

const cfg = {
  theme: 0,
  density: 200,
  speed: 1.5,
  gain: 1.0,
  zoom: 1.0,
  offX: 0.0,
  offY: 0.0,
  fluid: 0.6,
  stabilize: true,
  fps: 60,
};

// ---------- grid state ----------

let W = 2, H = 2, CELL = 6, GW = 1, GH = 1, SW = 3, SIZE = 9;
let FS = 1, SIMW = 1, SIMH = 1, SIMSW = 3, SIMSIZE = 9;

let simU, simV, simU0, simV0, simD, simD0, simP, simDiv, simCurl, simMask;
let jx, jy, jvx, jvy, hole, cbuf;
let chunks = [];
let ghost = null;

let img, buf32, luma, lumaReady = false;
let acanvas, actx;

// ---------- palettes (src/theme.rs) ----------

const ASH = {
  ramp: [0x000000, 0x3a3a35, 0x474741, 0x565650, 0x666660,
         0x787872, 0x8a8a84, 0x9c9c96, 0xb4b4ae, 0xccccc6],
  bg: 0x050505,
  smoke: [0x050505, 0x30302c, 0x3c3c37, 0x4a4a44, 0x585852],
  text: 0xd0d0ca,
};

const cR = c => (c >> 16) & 255;
const cG = c => (c >> 8) & 255;
const cB = c => c & 255;

function packRgb(r, g, b) {
  r = Math.max(0, Math.min(255, r | 0));
  g = Math.max(0, Math.min(255, g | 0));
  b = Math.max(0, Math.min(255, b | 0));
  return (r << 16) | (g << 8) | b;
}

function mixc(a, b, t) {
  return packRgb(cR(a) + (cR(b) - cR(a)) * t,
                 cG(a) + (cG(b) - cG(a)) * t,
                 cB(a) + (cB(b) - cB(a)) * t);
}

function scalec(c, f) {
  return packRgb(cR(c) * f, cG(c) * f, cB(c) * f);
}

function derivedTheme(top, gain) {
  const dark = scalec(top, 0.10);
  const ramp = [];
  for (let i = 0; i < 10; i++) ramp.push(scalec(mixc(dark, top, i / 9), gain));
  const bg = scalec(dark, 0.5);
  const smoke = [];
  const w = [0.0, 0.40, 0.55, 0.70, 0.85];
  for (let i = 0; i < 5; i++) smoke.push(scalec(mixc(bg, top, w[i]), gain));
  return { ramp, bg, smoke, text: mixc(top, 0xffffff, 0.78) };
}

function buildThemes(gain) {
  const ash = {
    ramp: ASH.ramp.map(c => scalec(c, gain)),
    bg: ASH.bg,
    smoke: ASH.smoke.map(c => scalec(c, gain)),
    text: ASH.text,
  };
  return [ash, derivedTheme(0x1a3e37, gain), derivedTheme(0x562b20, gain), derivedTheme(0x282e5d, gain)];
}

let themes = buildThemes(cfg.gain);
let curTheme = themes[0];

function abgr(c) {
  return ((255 << 24) | (cB(c) << 16) | (cG(c) << 8) | cR(c)) >>> 0;
}

let bgP = abgr(curTheme.bg);
let rampP = curTheme.ramp.map(abgr);
let smokeP = curTheme.smoke.map(abgr);
let textCss = "rgb(" + cR(curTheme.text) + "," + cG(curTheme.text) + "," + cB(curTheme.text) + ")";

function applyTheme() {
  curTheme = themes[cfg.theme] || themes[0];
  bgP = abgr(curTheme.bg);
  rampP = curTheme.ramp.map(abgr);
  smokeP = curTheme.smoke.map(abgr);
  textCss = "rgb(" + cR(curTheme.text) + "," + cG(curTheme.text) + "," + cB(curTheme.text) + ")";
}

// glyph bitmaps, 8 rows (src/render.rs)
const GLYPHS = [
  [0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00],
  [0x00, 0x00, 0x00, 0x18, 0x18, 0x00, 0x00, 0x00],
  [0x00, 0x18, 0x18, 0x00, 0x00, 0x18, 0x18, 0x00],
  [0x00, 0x00, 0x00, 0x00, 0x7E, 0x00, 0x00, 0x00],
  [0x00, 0x00, 0x7E, 0x00, 0x00, 0x7E, 0x00, 0x00],
  [0x00, 0x18, 0x18, 0x7E, 0x7E, 0x18, 0x18, 0x00],
  [0x42, 0x24, 0x18, 0x7E, 0x18, 0x24, 0x42, 0x00],
  [0x00, 0x24, 0x7E, 0x24, 0x24, 0x7E, 0x24, 0x00],
  [0x00, 0x62, 0x64, 0x08, 0x10, 0x26, 0x46, 0x00],
  [0x00, 0x3C, 0x7E, 0x66, 0x66, 0x7E, 0x3C, 0x00],
];

const BAYER = [
  0 / 16, 8 / 16, 2 / 16, 10 / 16,
  12 / 16, 4 / 16, 14 / 16, 6 / 16,
  3 / 16, 11 / 16, 1 / 16, 9 / 16,
  15 / 16, 7 / 16, 13 / 16, 5 / 16,
];

// ---------- layout ----------

function layout() {
  W = Math.max(2, Math.floor(window.innerWidth));
  H = Math.max(2, Math.floor(window.innerHeight));
  canvas.width = W;
  canvas.height = H;

  CELL = Math.max(2, Math.floor(W / cfg.density));
  GW = Math.max(1, Math.floor(W / CELL));
  GH = Math.max(1, Math.floor(H / CELL));
  SW = GW + 2;
  SIZE = SW * (GH + 2);

  jx = new Float32Array(SIZE);
  jy = new Float32Array(SIZE);
  jvx = new Float32Array(SIZE);
  jvy = new Float32Array(SIZE);
  hole = new Float32Array(SIZE);
  cbuf = new Float32Array(SIZE);
  chunks = [];

  FS = GW * GH > 12000 ? 2 : 1;
  SIMW = Math.ceil(GW / FS);
  SIMH = Math.ceil(GH / FS);
  SIMSW = SIMW + 2;
  SIMSIZE = SIMSW * (SIMH + 2);

  simU = new Float32Array(SIMSIZE);
  simV = new Float32Array(SIMSIZE);
  simU0 = new Float32Array(SIMSIZE);
  simV0 = new Float32Array(SIMSIZE);
  simD = new Float32Array(SIMSIZE);
  simD0 = new Float32Array(SIMSIZE);
  simP = new Float32Array(SIMSIZE);
  simDiv = new Float32Array(SIMSIZE);
  simCurl = new Float32Array(SIMSIZE);
  simMask = new Float32Array(SIMSIZE);

  acanvas = document.createElement("canvas");
  acanvas.width = GW;
  acanvas.height = GH;
  actx = acanvas.getContext("2d", { willReadFrequently: true });

  luma = new Uint8Array(GW * GH);
  lumaReady = false;

  img = ctx.createImageData(W, H);
  buf32 = new Uint32Array(img.data.buffer);

  stabRef = null;
  stabOff = { x: 0, y: 0 };
  stabTimer = 0;
  ghost = null;
}

// ---------- video sampling ----------

// The desktop app decodes the clip with ffmpeg `crop=900:540:190:180`
// (config.cfg) before scaling it to the grid. Keep the same framing here by
// sampling that normalized rectangle of the source video.
const CROP = {
  x: 190 / 1280,
  y: 180 / 720,
  w: 900 / 1280,
  h: 540 / 720,
};

function grabVideo() {
  if (!video || video.readyState < 2 || !video.videoWidth) return false;
  const vw = video.videoWidth, vh = video.videoHeight;
  const cx0 = CROP.x * vw, cy0 = CROP.y * vh;
  const cw = CROP.w * vw, ch = CROP.h * vh;
  const ca = GW / GH, va = cw / ch;
  let sw, sh, sx, sy;
  if (va > ca) {
    sh = ch; sw = ch * ca;
    sx = cx0 + (cw - sw) * 0.5; sy = cy0;
  } else {
    sw = cw; sh = cw / ca;
    sx = cx0; sy = cy0 + (ch - sh) * 0.5;
  }
  actx.drawImage(video, sx, sy, sw, sh, 0, 0, GW, GH);
  let data;
  try {
    data = actx.getImageData(0, 0, GW, GH).data;
  } catch (e) {
    return false;
  }
  const n = GW * GH;
  for (let i = 0, o = 0; i < n; i++, o += 4) {
    luma[i] = (data[o] * 77 + data[o + 1] * 150 + data[o + 2] * 29) >> 8;
  }
  lumaReady = true;
  return true;
}

function sampleLuma(x, y) {
  // Outside the frame is background. The Rust build clamps here, but clamping
  // repeats the edge row/column and turns the stem into a bright pillar when
  // zoom/offset sample past the bottom, so the wallpaper paints black instead.
  if (x < 0 || x > GW - 1 || y < 0 || y > GH - 1) return 0;
  const x0 = x | 0, y0 = y | 0;
  const x1 = x0 + 1 < GW ? x0 + 1 : GW - 1;
  const y1 = y0 + 1 < GH ? y0 + 1 : GH - 1;
  const tx = x - x0, ty = y - y0;
  const r0 = y0 * GW, r1 = y1 * GW;
  const a = luma[r0 + x0], b = luma[r0 + x1];
  const c = luma[r1 + x0], e = luma[r1 + x1];
  const top = a + (b - a) * tx;
  const bot = c + (e - c) * tx;
  return (top + (bot - top) * ty) / 255;
}

// Downsample the glyph-resolution luma to the fluid grid. The desktop app
// passes the same mask (vbuf) into fluid.rs, so smoke collides with the bloom
// and breaks it instead of flowing straight through.
function buildSimMask() {
  if (!simMask || simMask.length !== SIMSIZE) simMask = new Float32Array(SIMSIZE);
  const f = FS;
  for (let j = 1; j <= SIMH; j++) {
    let k = j * SIMSW + 1;
    const gy = (j - 0.5) * f - 0.5;
    const y0 = (j - 1) * f;
    for (let i = 1; i <= SIMW; i++, k++) {
      const gx = (i - 0.5) * f - 0.5;
      // The desktop app feeds `vbuf = video * (1 - hole)` back into fluid.rs as
      // the mask. Torn cells must stop blocking smoke, otherwise the fluid can
      // never get inside the bloom and the destruction cannot cascade.
      let hs = 0, hn = 0;
      for (let yy = 0; yy < f; yy++) {
        const py = y0 + yy;
        if (py >= GH) break;
        const row = (py + 1) * SW;
        for (let xx = 0; xx < f; xx++) {
          const px = (i - 1) * f + xx;
          if (px >= GW) break;
          hs += hole[px + 1 + row];
          hn++;
        }
      }
      const hm = hn > 0 ? hs / hn : 0;
      simMask[k] = sampleLuma(gx, gy) * (1 - hm);
    }
  }
}

// ---------- fluid (sim grid) ----------

function simIx(x, y) { return x + y * SIMSW; }

function setBnd(b, x) {
  const iw = SIMW, ih = SIMH, sw = SIMSW;
  for (let i = 1; i <= iw; i++) {
    x[i] = b === 2 ? -x[i + sw] : x[i + sw];
    x[i + (ih + 1) * sw] = b === 2 ? -x[i + ih * sw] : x[i + ih * sw];
  }
  for (let j = 1; j <= ih; j++) {
    x[j * sw] = b === 1 ? -x[1 + j * sw] : x[1 + j * sw];
    x[iw + 1 + j * sw] = b === 1 ? -x[iw + j * sw] : x[iw + j * sw];
  }
  x[0] = 0.5 * (x[1] + x[sw]);
  x[(ih + 1) * sw] = 0.5 * (x[1 + (ih + 1) * sw] + x[ih * sw]);
  x[iw + 1] = 0.5 * (x[iw] + x[1 + sw]);
  x[iw + 1 + (ih + 1) * sw] = 0.5 * (x[iw + (ih + 1) * sw] + x[iw + 1 + ih * sw]);
}

function linSolve(b, x, x0, a, c, iters) {
  const sw = SIMSW, iw = SIMW, ih = SIMH;
  const inv = 1 / c;
  for (let it = 0; it < iters; it++) {
    for (let j = 1; j <= ih; j++) {
      let k = j * sw + 1;
      for (let i = 1; i <= iw; i++, k++) {
        x[k] = (x0[k] + a * (x[k - 1] + x[k + 1] + x[k - sw] + x[k + sw])) * inv;
      }
    }
    setBnd(b, x);
  }
}

function advect(b, dd, d0, uu, vv) {
  const sw = SIMSW, iw = SIMW, ih = SIMH;
  for (let j = 1; j <= ih; j++) {
    let k = j * sw + 1;
    for (let i = 1; i <= iw; i++, k++) {
      let x = i - DT * uu[k];
      let y = j - DT * vv[k];
      if (x < 0.5) x = 0.5; else if (x > iw + 0.5) x = iw + 0.5;
      if (y < 0.5) y = 0.5; else if (y > ih + 0.5) y = ih + 0.5;
      const i0 = x | 0, j0 = y | 0;
      const s1 = x - i0, s0 = 1 - s1;
      const t1 = y - j0, t0 = 1 - t1;
      const a = j0 * sw + i0, c = a + sw;
      dd[k] = s0 * (t0 * d0[a] + t1 * d0[c]) + s1 * (t0 * d0[a + 1] + t1 * d0[c + 1]);
    }
  }
  setBnd(b, dd);
}

function project() {
  const sw = SIMSW, iw = SIMW, ih = SIMH;
  const uu = simU, vv = simV, pp = simP, dv = simDiv;
  for (let j = 1; j <= ih; j++) {
    let k = j * sw + 1;
    for (let i = 1; i <= iw; i++, k++) {
      dv[k] = -0.5 * (uu[k + 1] - uu[k - 1] + vv[k + sw] - vv[k - sw]);
      pp[k] = 0;
    }
  }
  setBnd(0, dv);
  setBnd(0, pp);
  linSolve(0, pp, dv, 1.0, 4.0, PROJ_ITERS);
  for (let j = 1; j <= ih; j++) {
    let k = j * sw + 1;
    for (let i = 1; i <= iw; i++, k++) {
      uu[k] -= 0.5 * (pp[k + 1] - pp[k - 1]);
      vv[k] -= 0.5 * (pp[k + sw] - pp[k - sw]);
    }
  }
  setBnd(1, uu);
  setBnd(2, vv);
}

function hash01(x, y, f) {
  let h = Math.imul(x, 374761393) ^ Math.imul(y, 668265263) ^ Math.imul(f, 2246822519);
  h = Math.imul(h ^ (h >>> 13), 1274126177);
  h ^= h >>> 16;
  return (h & 0xffff) / 65535;
}

function splatGrid(cx, cy, vx, vy, amt) {
  const rad = Math.max(2.5, 8 / FS);
  const sx = cx / FS, sy = cy / FS, svx = vx / FS, svy = vy / FS;
  const iw = SIMW, ih = SIMH, sw = SIMSW;
  const i0 = Math.max(1, Math.floor(sx - rad));
  const i1 = Math.min(iw, Math.ceil(sx + rad));
  const j0 = Math.max(1, Math.floor(sy - rad));
  const j1 = Math.min(ih, Math.ceil(sy + rad));
  const inv = 1 / (rad * rad);
  for (let j = j0; j <= j1; j++) {
    for (let i = i0; i <= i1; i++) {
      const dx = i - sx, dy = j - sy;
      const q = (dx * dx + dy * dy) * inv;
      if (q >= 1) continue;
      const w = (1 - q) * (1 - q);
      const k = j * sw + i;
      simD[k] += EMIT * DT * w * amt;
      simU[k] += svx * w * COUPLE;
      simV[k] += svy * w * COUPLE;
    }
  }
}

function forces(t, frame, mask) {
  const sw = SIMSW, iw = SIMW, ih = SIMH;
  const uu = simU, vv = simV, dd = simD, curl = simCurl;
  const f = FS;
  for (let j = 1; j <= ih; j++) {
    let k = j * sw + 1;
    for (let i = 1; i <= iw; i++, k++) {
      curl[k] = 0.5 * (vv[k + 1] - vv[k - 1] - uu[k + sw] + uu[k - sw]);
    }
  }
  for (let j = 2; j < ih; j++) {
    let k = j * sw + 2;
    for (let i = 2; i < iw; i++, k++) {
      // inside the bloom: damp the flow, exactly like fluid.rs
      if (mask[k] > 0.22) { uu[k] *= 0.6; vv[k] *= 0.6; continue; }
      const nx0 = 0.5 * (Math.abs(curl[k + 1]) - Math.abs(curl[k - 1]));
      const ny0 = 0.5 * (Math.abs(curl[k + sw]) - Math.abs(curl[k - sw]));
      const len = Math.sqrt(nx0 * nx0 + ny0 * ny0) + 1e-5;
      const c = curl[k];
      uu[k] += VORT * (ny0 / len) * c * DT;
      vv[k] -= VORT * (nx0 / len) * c * DT;
      vv[k] -= BUOY * dd[k] * DT;
      // flow hitting the bloom edge: reflect it and dent the jelly
      if (mask[k + 1] > 0.22 || mask[k - 1] > 0.22 ||
          mask[k + sw] > 0.22 || mask[k - sw] > 0.22) {
        const gx = mask[k + 1] - mask[k - 1];
        const gy = mask[k + sw] - mask[k - sw];
        const gl = Math.sqrt(gx * gx + gy * gy) + 1e-5;
        const nx = -gx / gl, ny = -gy / gl;
        const vn = uu[k] * nx + vv[k] * ny;
        if (vn < 0) { uu[k] -= vn * nx * 0.9; vv[k] -= vn * ny * 0.9; }
        const toward = -vn * f; // grid cells per second, like the app
        if (toward > 2.0 && dd[k] > 0.10) {
          const h = hash01(i, j, (frame / 2) | 0);
          const gcx = (i - 0.5) * f + 0.5;
          const gcy = (j - 0.5) * f + 0.5;
          jellyImpact(gcx, gcy, nx, ny, uu[k] * f, vv[k] * f,
                      toward * dd[k], h);
        }
      }
      uu[k] += Math.sin(t * 0.6 + j * 0.08) * 2.0 * DT;
      vv[k] += Math.cos(t * 0.5 + i * 0.07) * 2.0 * DT;
      uu[k] += (hash01(i, j, frame) - 0.5) * 30.0 * DT;
      vv[k] += (hash01(j, i, frame * 7919) - 0.5) * 30.0 * DT;
      uu[k] = Math.max(-240, Math.min(240, uu[k] * DAMP));
      vv[k] = Math.max(-240, Math.min(240, vv[k] * DAMP));
    }
  }
}

function stepFluid(t, frame, mask) {
  forces(t, frame, mask);
  project();
  simU0.set(simU);
  simV0.set(simV);
  advect(1, simU, simU0, simU0, simV0);
  advect(2, simV, simV0, simU0, simV0);
  project();
  simD0.set(simD);
  const a = DT * DIFF;
  linSolve(0, simD, simD0, a, 1 + 4 * a, DIFF_ITERS);
  simD0.set(simD);
  advect(0, simD, simD0, simU, simV);
  for (let j = 1; j <= SIMH; j++) {
    let k = j * SIMSW + 1;
    for (let i = 1; i <= SIMW; i++, k++) {
      simD[k] = Math.max(0, Math.min(DMAX, simD[k] * DECAY - FADE));
    }
  }
}

function densityAt(gx, gy) {
  let x = gx / FS, y = gy / FS;
  if (x < 1) x = 1; else if (x > SIMW) x = SIMW;
  if (y < 1) y = 1; else if (y > SIMH) y = SIMH;
  const x0 = x | 0, y0 = y | 0;
  const x1 = x0 + 1 <= SIMW ? x0 + 1 : SIMW;
  const y1 = y0 + 1 <= SIMH ? y0 + 1 : SIMH;
  const tx = x - x0, ty = y - y0;
  const r0 = y0 * SIMSW, r1 = y1 * SIMSW;
  const a = simD[r0 + x0], b = simD[r0 + x1];
  const c = simD[r1 + x0], e = simD[r1 + x1];
  const top = a + (b - a) * tx;
  const bot = c + (e - c) * tx;
  return top + (bot - top) * ty;
}

// The desktop app gets its smoke and its destruction from the pointer. A
// wallpaper has no pointer, so a virtual hand keeps dragging across the bloom,
// injecting smoke and velocity exactly like a mouse drag, and tears the glyphs
// it passes over. Two slower emitters add drifting wisps for atmosphere.
function pickTarget() {
  const seed = (frameId / 7) | 0;
  for (let n = 0; n < 14; n++) {
    const x = GW * (0.30 + 0.40 * hash01(n * 3 + 1, seed, 101));
    const y = GH * (0.26 + 0.42 * hash01(n * 5 + 2, seed, 211));
    if (sampleLuma(x, y) > 0.26) return { x, y };
  }
  return { x: GW * 0.5, y: GH * 0.52 };
}

function ghostStep() {
  if (!ghost) ghost = { x: GW * 0.5, y: GH * 0.5, tx: GW * 0.5, ty: GH * 0.5, wait: 0.3 };
  if (ghost.wait > 0) {
    ghost.wait -= DT;
    if (ghost.wait > 0) return;
  }
  const dx = ghost.tx - ghost.x, dy = ghost.ty - ghost.y;
  const d = Math.sqrt(dx * dx + dy * dy);
  if (d < 3.0) {
    const p = pickTarget();
    ghost.tx = p.x; ghost.ty = p.y;
    ghost.wait = 0.08 + 0.35 * hash01((frameId / 3) | 0, 9, 7);
    return;
  }
  const SP = 200.0; // glyph cells per second, like a fast mouse drag
  const vx = dx / d * SP, vy = dy / d * SP;
  ghost.x += vx * DT;
  ghost.y += vy * DT;
  splatGrid(ghost.x, ghost.y, vx, vy, 1.0);
  const lg = sampleLuma(ghost.x, ghost.y);
  if (lg > 0.20 && (frameId & 3) === 0) {
    // Passing over bright glyphs rips them the way a fluid impact does in the
    // Rust build (jitter, holes and the occasional flying chunk).
    const hh = hash01((ghost.x + 1) | 0, (ghost.y + 1) | 0, frameId);
    jellyImpact(ghost.x, ghost.y, -vx / SP, -vy / SP, vx, vy,
                2.5 + 7.0 * lg, hh);
  }
}

function ambient(t) {
  const amt = cfg.fluid;
  if (amt <= 0.001) return;
  for (let e = 0; e < 2; e++) {
    const a = t * 0.28 + e * 3.1416;
    const gx = (0.5 + 0.34 * Math.sin(a * 1.1 + e * 1.7)) * GW;
    const gy = (0.5 + 0.34 * Math.cos(a * 0.85 + e * 2.3)) * GH;
    const vx = Math.cos(a * 1.1 + e * 1.7) * 0.34 * GW * 0.8;
    const vy = -Math.sin(a * 0.85 + e * 2.3) * 0.34 * GH * 0.8;
    splatGrid(gx, gy,
      Math.max(-220, Math.min(220, vx)),
      Math.max(-220, Math.min(220, vy)), amt * 0.35);
  }
  ghostStep();
}

// ---------- jelly (grid) ----------

function jellyImpact(cx, cy, nx, ny, fvx, fvy, imp, h) {
  const xi = Math.floor(cx), yi = Math.floor(cy);
  for (let dy = -3; dy <= 3; dy++) {
    for (let dx = -3; dx <= 3; dx++) {
      const px = xi + dx, py = yi + dy;
      if (px < 1 || px > GW || py < 1 || py > GH) continue;
      const fall = Math.max(0, 1.0 - (dx * dx + dy * dy) / 10.0);
      if (fall <= 0) continue;
      const k = px + py * SW;
      jvx[k] += (-nx * imp * 6.0 + fvx * 0.10) * fall;
      jvy[k] += (-ny * imp * 6.0 + fvy * 0.10) * fall;
    }
  }
  if (imp > 1.2) {
    for (let dy = -2; dy <= 2; dy++) {
      for (let dx = -2; dx <= 2; dx++) {
        const px = xi + dx, py = yi + dy;
        if (px < 1 || px > GW || py < 1 || py > GH) continue;
        const g = Math.exp(-(dx * dx + dy * dy) / 3.0);
        const k = px + py * SW;
        hole[k] = Math.min(1.0, hole[k] + g * 0.5 * (Math.min(3.0, imp) / 3.0));
      }
    }
    if (h < 0.10 && chunks.length < 48) {
      const patch = new Float32Array(49);
      for (let py = 0; py < 7; py++) {
        for (let px = 0; px < 7; px++) {
          const sx = xi + px - 3, sy = yi + py - 3;
          patch[py * 7 + px] = (sx >= 1 && sx <= GW && sy >= 1 && sy <= GH)
            ? (luma[(sy - 1) * GW + (sx - 1)] / 255) * (1 - hole[sx + sy * SW]) : 0;
        }
      }
      const sp = 10.0 + imp * 5.0;
      chunks.push({
        x: cx, y: cy,
        vx: nx * sp + fvx * 0.35, vy: ny * sp + fvy * 0.35,
        rot: 0, vr: ((h * 37.0) % 1) * 6.0 - 3.0,
        life: 1.6, max: 1.6, r: 3.5, patch,
      });
    }
  }
}

function jellyUpdate() {
  const sw = SW, gw = GW, gh = GH;
  for (let j = 2; j < gh; j++) {
    let k = j * sw + 2;
    for (let i = 2; i < gw; i++, k++) {
      const lx = jx[k - 1] + jx[k + 1] + jx[k - sw] + jx[k + sw] - 4.0 * jx[k];
      const ly = jy[k - 1] + jy[k + 1] + jy[k - sw] + jy[k + sw] - 4.0 * jy[k];
      jvx[k] = (jvx[k] + (-60.0 * jx[k] + 140.0 * lx) * DT) * 0.90;
      jvy[k] = (jvy[k] + (-60.0 * jy[k] + 140.0 * ly) * DT) * 0.90;
    }
  }
  for (let j = 1; j <= gh; j++) {
    let k = j * sw + 1;
    for (let i = 1; i <= gw; i++, k++) {
      jx[k] = Math.max(-7, Math.min(7, jx[k] + jvx[k] * DT));
      jy[k] = Math.max(-7, Math.min(7, jy[k] + jvy[k] * DT));
      hole[k] *= 0.94;
    }
  }
  for (const c of chunks) {
    c.x += c.vx * DT; c.y += c.vy * DT;
    c.vx *= 0.965; c.vy = c.vy * 0.965 + 10.0 * DT;
    c.rot += c.vr * DT; c.life -= DT;
  }
  chunks = chunks.filter(c => c.life > 0);
}

function renderChunks() {
  cbuf.fill(0);
  for (const c of chunks) {
    const t = c.life / c.max;
    const sc = 0.6 + 0.4 * t;
    const rad = c.r * sc + 1.0;
    const ri = Math.ceil(rad);
    const cx = Math.round(c.x), cy = Math.round(c.y);
    const ca = Math.cos(c.rot), sa = Math.sin(c.rot);
    const y0 = Math.max(1, cy - ri), y1 = Math.min(GH, cy + ri);
    const x0 = Math.max(1, cx - ri), x1 = Math.min(GW, cx + ri);
    for (let y = y0; y <= y1; y++) {
      for (let x = x0; x <= x1; x++) {
        const dx = x - cx, dy = y - cy;
        const lx = (dx * ca + dy * sa) / sc;
        const ly = (-dx * sa + dy * ca) / sc;
        const uu = lx + 3.0, vv = ly + 3.0;
        if (uu < 0 || uu > 6 || vv < 0 || vv > 6) continue;
        const dist = Math.sqrt(dx * dx + dy * dy);
        const edge = Math.max(0, Math.min(1, 1.0 - dist / rad));
        const u0 = uu | 0, v0 = vv | 0;
        const u1 = Math.min(6, u0 + 1), v1 = Math.min(6, v0 + 1);
        const tu = uu - u0, tv = vv - v0;
        const val = (c.patch[v0 * 7 + u0] * (1 - tu) + c.patch[v0 * 7 + u1] * tu) * (1 - tv)
                  + (c.patch[v1 * 7 + u0] * (1 - tu) + c.patch[v1 * 7 + u1] * tu) * tv;
        cbuf[x + y * SW] += val * edge * Math.pow(t, 0.7);
      }
    }
  }
}

// ---------- stabilization ----------

let stabRef = null;
let stabOff = { x: 0, y: 0 };
let stabTimer = 0;

function stabilizeUpdate(dt) {
  if (!cfg.stabilize || !lumaReady) {
    stabOff.x += (0 - stabOff.x) * 0.1;
    stabOff.y += (0 - stabOff.y) * 0.1;
    stabRef = null;
    return;
  }
  stabTimer += dt;
  if (stabTimer < 0.35) return;
  stabTimer = 0;

  let sx = 0, sy = 0, sw = 0;
  for (let j = 0; j < GH; j += 3) {
    const row = j * GW;
    for (let i = 0; i < GW; i += 3) {
      const l = luma[row + i];
      if (l > 40) { sx += i * l; sy += j * l; sw += l; }
    }
  }
  if (sw <= 0) return;
  const cx = sx / sw, cy = sy / sw;
  if (!stabRef) { stabRef = { x: cx, y: cy }; return; }
  stabRef.x += (cx - stabRef.x) * 0.02;
  stabRef.y += (cy - stabRef.y) * 0.02;
  let tx = (stabRef.x - cx) * 0.8;
  let ty = (stabRef.y - cy) * 0.8;
  tx = Math.max(-8, Math.min(8, tx));
  ty = Math.max(-8, Math.min(8, ty));
  stabOff.x += (tx - stabOff.x) * 0.2;
  stabOff.y += (ty - stabOff.y) * 0.2;
}

// ---------- render ----------

let zoomWheel = 1.0;
let zoomWheelTarget = 1.0;
let zoomTimer = 0;

function zoomValue() {
  return cfg.zoom * zoomWheel;
}

function render() {
  const gw = GW, gh = GH, cell = CELL, Wl = W;
  const ccx = (gw - 1) * 0.5, ccy = (gh - 1) * 0.5;
  let zoom = zoomValue();
  if (zoom < 0.05) zoom = 0.05;
  const offX = cfg.offX * gw + stabOff.x;
  const offY = cfg.offY * gh + stabOff.y;
  const buf = buf32;
  const bayer = BAYER;

  renderChunks();
  buf.fill(bgP);

  for (let j = 1; j <= gh; j++) {
    const jm = (j & 3) << 2;
    for (let i = 1; i <= gw; i++) {
      const k = i + j * SW;
      const px = i - 1, py = j - 1;
      let sx = ccx + (px - ccx) / zoom - jx[k] + offX;
      let sy = ccy + (py - ccy) / zoom - jy[k] + offY;
      let l = sampleLuma(sx, sy) * (1.0 - hole[k]);
      const cl = cbuf[k];
      if (cl > l) l = cl;

      let gi, fgP;
      if (l > 0.07) {
        const bay = bayer[(i & 3) | jm] - 0.5;
        let idx = Math.floor(l * 9.999 + bay);
        if (idx < 1) idx = 1; else if (idx > 9) idx = 9;
        gi = idx;
        fgP = rampP[gi];
      } else {
        const n = hash01(i, j, (frameId / 3) | 0);
        const dv = densityAt(i, j) * (0.90 + 0.20 * n);
        if (dv < 0.03) { gi = 0; fgP = bgP; }
        else if (dv < 0.22) { gi = 1; fgP = smokeP[1]; }
        else if (dv < 0.55) { gi = 2; fgP = smokeP[2]; }
        else if (dv < 0.95) { gi = 2; fgP = smokeP[3]; }
        else { gi = 4; fgP = smokeP[4]; }
      }

      const bits8 = GLYPHS[gi];
      const px0 = px * cell, py0 = py * cell;
      for (let yy = 0; yy < cell; yy++) {
        const bits = bits8[(yy * 8 / cell) | 0];
        if (!bits) continue;
        const rowBase = (py0 + yy) * Wl + px0;
        for (let xx = 0; xx < cell; xx++) {
          if (bits & (0x80 >> ((xx * 8 / cell) | 0))) buf[rowBase + xx] = fgP;
        }
      }
    }
  }

  ctx.putImageData(img, 0, 0);

  if (zoomTimer > 0) {
    ctx.fillStyle = textCss;
    ctx.font = "20px monospace";
    ctx.fillText(Math.round(zoom * 100) + "%", 14, 30);
  }
}

// ---------- input ----------

let prevMouse = null;

window.addEventListener("mousemove", e => {
  const cx = e.clientX / CELL + 0.5;
  const cy = e.clientY / CELL + 0.5;
  let vx = 0, vy = 0;
  if (prevMouse) {
    vx = (cx - prevMouse[0]) / DT;
    vy = (cy - prevMouse[1]) / DT;
  }
  vx = Math.max(-220, Math.min(220, vx));
  vy = Math.max(-220, Math.min(220, vy));
  prevMouse = [cx, cy];
  // The fluid step now dents the bloom itself when smoke hits it, so the
  // pointer only has to inject velocity/density here (same as the app).
  splatGrid(cx, cy, vx, vy, 1.0);
});

window.addEventListener("mouseout", () => { prevMouse = null; });
window.addEventListener("blur", () => { prevMouse = null; });

window.addEventListener("wheel", e => {
  if (e.deltaY === 0) return;
  const step = e.deltaY > 0 ? 0.94 : 1.06;
  zoomWheelTarget = Math.max(0.5, Math.min(2.5, zoomWheelTarget * step));
  zoomTimer = 2.0;
}, { passive: true });

// ---------- loop ----------

let paused = false;
let lastDraw = 0;
let lastStep = 0;
let frameId = 0;
let simTime = 0;

function loop(nowMs) {
  requestAnimationFrame(loop);
  if (paused) return;

  const now = nowMs / 1000;
  if (cfg.fps > 0 && now - lastDraw < 1.0 / cfg.fps) return;
  lastDraw = now;

  zoomWheel += (zoomWheelTarget - zoomWheel) * 0.07;
  if (zoomTimer > 0) zoomTimer -= DT;

  grabVideo();
  buildSimMask();

  if (lastStep === 0) lastStep = now;
  let guard = 0;
  while (now - lastStep >= DT && guard < 3) {
    ambient(simTime);
    stepFluid(simTime, frameId, simMask);
    jellyUpdate();
    simTime += DT;
    frameId++;
    lastStep += DT;
    guard++;
  }
  if (now - lastStep > 0.5) lastStep = now;

  stabilizeUpdate(DT * (guard || 1));

  render();
}

// ---------- Wallpaper Engine ----------

function setVideo(src) {
  if (!src) return;
  video.src = src;
  const p = video.play();
  if (p && p.catch) p.catch(() => {});
}

window.wallpaperPropertyListener = {
  applyUserProperties(p) {
    if (p.theme !== undefined) {
      cfg.theme = Math.max(0, Math.min(3, Number(p.theme.value) | 0));
      applyTheme();
    }
    if (p.density !== undefined) {
      cfg.density = Math.max(80, Math.min(320, Number(p.density.value)));
      layout();
    }
    if (p.speed !== undefined) {
      cfg.speed = Math.max(0.25, Math.min(3, Number(p.speed.value)));
      video.playbackRate = cfg.speed;
    }
    if (p.brightness !== undefined) {
      cfg.gain = Math.max(0.5, Math.min(3, Number(p.brightness.value)));
      themes = buildThemes(cfg.gain);
      applyTheme();
    }
    if (p.zoom !== undefined) cfg.zoom = Math.max(0.5, Math.min(2.5, Number(p.zoom.value)));
    if (p.offsetx !== undefined) cfg.offX = Math.max(-0.5, Math.min(0.5, Number(p.offsetx.value)));
    if (p.offsety !== undefined) cfg.offY = Math.max(-0.5, Math.min(0.5, Number(p.offsety.value)));
    if (p.fluid !== undefined) cfg.fluid = Math.max(0, Math.min(1, Number(p.fluid.value)));
    if (p.stabilize !== undefined) cfg.stabilize = !!p.stabilize.value;
    if (p.fps !== undefined) cfg.fps = Math.max(15, Math.min(144, Number(p.fps.value)));
    if (p.video !== undefined && p.video.value) {
      let src = String(p.video.value);
      if (/^[A-Za-z]:[\\/]/.test(src)) src = "file:///" + src.replace(/\\/g, "/");
      else if (src.startsWith("/")) src = "file://" + src;
      setVideo(src);
    }
  },
  setPaused(v) {
    paused = !!v;
    if (paused) {
      video.pause();
    } else {
      const pr = video.play();
      if (pr && pr.catch) pr.catch(() => {});
    }
  },
};

// ---------- boot ----------

applyTheme();
layout();
video.playbackRate = cfg.speed;
video.addEventListener("loadeddata", () => {
  const p = video.play();
  if (p && p.catch) p.catch(() => {});
});
const bootPlay = video.play();
if (bootPlay && bootPlay.catch) bootPlay.catch(() => {});
window.addEventListener("resize", () => { layout(); });
requestAnimationFrame(loop);
