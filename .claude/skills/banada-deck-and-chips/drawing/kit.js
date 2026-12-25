// Chips with depth: each is painted as colour, height and shine, then lit once
// from the top left into one flat picture. What moves is a picture of its own on
// top: `pulse` breathes, `spin` turns round the chip.
const TAU = Math.PI * 2, D2R = Math.PI / 180;
const VC = ['#35e0a8', '#45a8ff', '#ffa23f', '#ff5fb2', '#a47cff'];
const cv = (w, h) => Object.assign(document.createElement('canvas'), { width: w, height: h });
const seeded = s => () => (s = (s * 48271) % 2147483647) / 2147483647;
const rgb = h => [1, 3, 5].map(i => parseInt(h.slice(i, i + 2), 16));
const mix = (a, b, t) => { a = rgb(a); b = rgb(b); return '#' + a.map((v, i) => Math.round(v + (b[i] - v) * t).toString(16).padStart(2, '0')).join(''); };
const lite = (c, t) => mix(c, '#ffffff', t), dim = (c, t) => mix(c, '#05060f', t);
const rgba = (c, a) => `rgba(${rgb(c)},${a})`;
const pol = (a, r) => [256 + Math.cos(a * D2R) * r, 256 + Math.sin(a * D2R) * r];

class Paint {
  constructor(w, h, k) {
    this.w = w; this.h = h; this.k = k;
    [this.C, this.H, this.M, this.G, this.S] = [0, 0, 0, 0, 0].map(() => { const g = cv(w * k, h * k).getContext('2d', { willReadFrequently: true }); g.scale(k, k); g.lineJoin = g.lineCap = 'round'; return g; });
    this.H.fillStyle = '#000'; this.H.fillRect(0, 0, w, h); this.M.fillStyle = '#000'; this.M.fillRect(0, 0, w, h);
  }
  get all() { return [this.C, this.H, this.M, this.G, this.S]; }
  // Run `fn` with every layer moved the same way.
  within(place, fn) { this.all.forEach(g => { g.save(); place(g); }); fn(); this.all.forEach(g => g.restore()); }
  at(a, r, fn) { this.within(g => { g.translate(256, 256); g.rotate(a * D2R + Math.PI / 2); g.translate(0, -r); }, fn); }
  clip(trace, fn) { this.within(g => { g.beginPath(); trace(g); g.clip(); }, fn); }
  // `c` colour, `h` height 0..1, `m` metal 0..1, `s` shine 0..1. A function is given the context.
  put(trace, { c, h, m = 0, s = .3, line = 0, a = 1 }) {
    const go = (g, st) => { if (st == null) return; g.globalAlpha = a; g.beginPath(); trace(g); const v = typeof st === 'function' ? st(g) : st; if (line) { g.strokeStyle = v; g.lineWidth = line; g.stroke(); } else { g.fillStyle = v; g.fill(); } g.globalAlpha = 1; };
    const grey = v => typeof v === 'number' ? `rgb(${[0, 0, 0].fill(Math.round(v * 255))})` : v;
    go(this.C, c); go(this.H, h == null ? null : grey(h)); go(this.M, c == null ? null : `rgb(${Math.round(m * 255)},${Math.round(s * 255)},0)`);
  }
  // Light it. `deep` is how much the heights stand out.
  lit(deep = 5, soft = 1.6) {
    const W = this.w * this.k, H = this.h * this.k, n = W * H;
    const c = this.C.getImageData(0, 0, W, H), hd = this.H.getImageData(0, 0, W, H).data, md = this.M.getImageData(0, 0, W, H).data, d = c.data;
    let z = new Float32Array(n); for (let i = 0; i < n; i++) z[i] = hd[i * 4] / 255;
    const blur = (src, r) => { r = Math.max(1, Math.round(r)); const t = new Float32Array(n), o = new Float32Array(n), q = 2 * r + 1;
      for (let y = 0; y < H; y++) { let s = 0, b = y * W; for (let x = -r; x <= r; x++) s += src[b + Math.min(W - 1, Math.max(0, x))]; for (let x = 0; x < W; x++) { t[b + x] = s / q; s += src[b + Math.min(W - 1, x + r + 1)] - src[b + Math.max(0, x - r)]; } }
      for (let x = 0; x < W; x++) { let s = 0; for (let y = -r; y <= r; y++) s += t[Math.min(H - 1, Math.max(0, y)) * W + x]; for (let y = 0; y < H; y++) { o[y * W + x] = s / q; s += t[Math.min(H - 1, y + r + 1) * W + x] - t[Math.max(0, y - r) * W + x]; } } return o; };
    z = blur(blur(z, soft * this.k), soft * this.k * .6); const far = blur(blur(z, 9 * this.k), 9 * this.k);
    const L = [-.48, -.62, .62], hv = [-.27, -.35, .9], f = deep * 14 / 1;
    for (let y = 0; y < H; y++) for (let x = 0; x < W; x++) {
      const i = y * W + x, j = i * 4; if (!d[j + 3]) continue;
      const l = x ? i - 1 : i, r = x < W - 1 ? i + 1 : i, u = y ? i - W : i, b = y < H - 1 ? i + W : i;
      let nx = -(z[r] - z[l]) * f * this.k, ny = -(z[b] - z[u]) * f * this.k; const q = 1 / Math.sqrt(nx * nx + ny * ny + 1); nx *= q; ny *= q; const nz = q;
      const m = md[j] / 255, s = md[j + 1] / 255;
      const dif = Math.max(0, nx * L[0] + ny * L[1] + nz * L[2]) / L[2], ao = Math.max(.45, Math.min(1.12, 1 + (z[i] - far[i]) * 1.5));
      let k = (.42 + .58 * dif) * ao;
      // Metal mirrors a bright sky over a dark ground.
      const e = -ny * .8 - nx * .55 + (1 - (x + y) / (W + H)) * .35, sky = .5 + .75 * Math.max(0, Math.min(1, (e + .35) * 1.15)) + .55 * Math.exp(-((e - .42) ** 2) * 42);
      k = k * (1 - m) + sky * ao * m;
      const sp = Math.pow(Math.max(0, nx * hv[0] + ny * hv[1] + nz * hv[2]), 60) * (1 - Math.pow(nz, 30) * .97) * s * 260;
      for (let q = 0; q < 3; q++) d[j + q] = Math.min(255, d[j + q] * k + sp * (m ? .4 + d[j + q] / 255 * .8 : 1));
    }
    const out = cv(W, H); out.getContext('2d').putImageData(c, 0, 0); return out;
  }
}
const circle = (r, x = 256, y = 256) => g => { g.moveTo(x + r, y); g.arc(x, y, r, 0, TAU); };
const band = (r0, r1) => g => { g.moveTo(256 + r1, 256); g.arc(256, 256, r1, 0, TAU); g.moveTo(256 + r0, 256); g.arc(256, 256, r0, 0, TAU, true); };
const wedge = (a, half, r0, r1) => g => { g.arc(256, 256, r1, (a - half) * D2R, (a + half) * D2R); g.arc(256, 256, r0, (a + half) * D2R, (a - half) * D2R, true); g.closePath(); };
const poly = pts => g => { pts.forEach((p, i) => g[i ? 'lineTo' : 'moveTo'](...p)); g.closePath(); };
// A path in a 24 box, its middle at (x, y).
const icon = (d, x, y, s) => { const p = new Path2D(d); return g => { const q = new Path2D(); q.addPath(p, new DOMMatrix([s, 0, 0, s, x - 12 * s, y - 12 * s])); g._p = q; }; };
Paint.prototype.icon = function (d, x, y, s, o) { const q = new Path2D(); q.addPath(new Path2D(d), new DOMMatrix([s, 0, 0, s, x - 12 * s, y - 12 * s])); const real = [this.C, this.H, this.M], st = [o.c, o.h == null ? null : `rgb(${[0, 0, 0].fill(Math.round(o.h * 255))})`, `rgb(${Math.round((o.m || 0) * 255)},${Math.round((o.s ?? .3) * 255)},0)`]; real.forEach((g, i) => { if (st[i] == null) return; if (o.line) { g.strokeStyle = st[i]; g.lineWidth = o.line; g.stroke(q); } else { g.fillStyle = st[i]; g.fill(q, 'evenodd'); } }); };
const radial = (x, y, r0, r1, stops) => g => { const q = g.createRadialGradient(x, y, r0, x, y, r1); stops.forEach(([t, c]) => q.addColorStop(t, typeof c === 'number' ? `rgb(${[0, 0, 0].fill(Math.round(c * 255))})` : c)); return q; };
const linear = (x0, y0, x1, y1, stops) => g => { const q = g.createLinearGradient(x0, y0, x1, y1); stops.forEach(([t, c]) => q.addColorStop(t, typeof c === 'number' ? `rgb(${[0, 0, 0].fill(Math.round(c * 255))})` : c)); return q; };
const conic = (a, stops) => g => { const q = g.createConicGradient(a * D2R, 256, 256); stops.forEach(([t, c]) => q.addColorStop(t, c)); return q; };
const SIX = [30, 90, 150, 210, 270, 330];
const TXT = ['5', '10', '25', '50', '100', '1K'];
