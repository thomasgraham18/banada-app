const PAW = 'M12 12.5C16 12.500 19 16 18 19C17 21.500 14.500 19.500 12 19.500C9.500 19.500 7 21.500 6 19C5 16 8 12.500 12 12.500ZM5.5 8.5a2.4 2.9 0 1 0 .1 0ZM9.5 4.5a2.4 2.9 0 1 0 .1 0ZM14.500 4.500a2.400 2.900 0 1 0 .1 0ZM18.500 8.500a2.400 2.900 0 1 0 .1 0Z';
const CROWN = 'M3.4 19L1.6 7.5L7.8 11.8L12 4L16.2 11.8L22.4 7.5L20.600 19Z';
// Fish, snowflake, star, shell and moon: the deck's suits in their own colours, and the shell for pink.
const MARK = [['M2 12Q9 4 16 12L22 7V17L16 12Q9 20 2 12Z', 0], ['M12 2V22M3.3 7L20.7 17M3.3 17L20.7 7M9 3.5L12 6.5L15 3.5M9 20.5L12 17.5L15 20.5', 2.6], ['M12 2.5L14.8 9L21.8 9.6L16.5 14.2L18.1 21L12 17.4L5.9 21L7.5 14.2L2.2 9.6L9.2 9Z', 0], ['M9 20.500L8.500 17.500C4.500 15.500 2 12 2.500 8.500C4 4.500 8 2.800 12 2.800C16 2.800 20 4.500 21.500 8.500C22 12 19.500 15.500 15.500 17.500L15 20.500ZM11.300 6L11.500 16H12.500L12.700 6ZM6.800 7.500L9.600 16L10.400 15.700L8 7ZM17.200 7.500L14.400 16L13.600 15.700L16 7Z', 0], ['M15 3Q5 5 5 13Q6 21 14 21.5Q19 21 20.5 17Q12 18 11.5 11Q11.5 6 15 3Z', 0]];
const GOLD = '#f0b63e', IRON = '#2a2d3a';
const AUR = ['#5ef2c2', '#7ff0ff', '#7f9cff', '#b49cff', '#ff8fd0', '#7ff0ff', '#5ef2c2'];
const grain = (P, seed, n, r0, r1, col, h, a = .5, sz = 4) => { const r = seeded(seed); for (let i = 0; i < n; i++) { const t = r() * 360, d = Math.sqrt(r0 * r0 + r() * (r1 * r1 - r0 * r0)), [x, y] = pol(t, d); P.put(circle(sz * (.4 + r() * .8), x, y), { c: col, h, a: a * r(), s: 0 }); } };

const NEW = {
  // ---------------- Cut ice set in enamel; an aurora goes round the middle.
  standard: {
    face(P, v) {
      const big = v === 5, m = big ? '#dff3ff' : VC[v];
      P.put(circle(254), { c: big ? '#8fb3d9' : dim(m, .55), h: .3, m: .7, s: .8 });
      P.put(circle(247), { c: big ? '#c9e4f7' : m, h: .62, m: .55, s: .9 });
      P.put(circle(236), { c: big ? '#7ea6cf' : mix(m, '#0a1130', .74), h: .36, s: .7 });
      SIX.forEach((a, i) => {
        // A cut stone: a table with four slopes round it.
        const w = 13, r0 = 176, r1 = 243, col = big ? AUR[i] : m, o = (da, r) => pol(a + da, r), i0 = r0 + 15, i1 = r1 - 13, iw = 8;
        P.put(wedge(a, w + 1.6, r0 - 3, r1 + 4), { c: big ? '#54749b' : dim(m, .72), h: .25, s: .4 });
        P.put(wedge(a, w, r0, r1), { c: col, h: .7, s: 1 });
        P.put(poly([o(-w, r1), o(w, r1), o(iw, i1), o(-iw, i1)]), { c: lite(col, .5), h: .76, s: 1 });
        P.put(poly([o(-w, r0), o(-w, r1), o(-iw, i1), o(-iw, i0)]), { c: lite(col, .22), h: .76, s: 1 });
        P.put(poly([o(w, r0), o(w, r1), o(iw, i1), o(iw, i0)]), { c: dim(col, .28), h: .76, s: 1 });
        P.put(poly([o(-w, r0), o(w, r0), o(iw, i0), o(-iw, i0)]), { c: dim(col, .4), h: .76, s: 1 });
        P.put(wedge(a, iw, i0, i1), { c: col, h: .95, s: 1 });
        P.put(poly([o(-iw, i1), o(0, i1), o(-iw + 3, i0), o(-iw, i0)]), { c: lite(col, .55), a: .75, s: 1 });
        P.at(a + 30, 210, () => { const [d, line] = big ? MARK[1] : MARK[v]; P.icon(d, 0, 0, v === 0 ? 2.15 : 1.85, { c: big ? '#f4fbff' : lite(m, .15), h: .66, m: .5, s: .9, line: line * 1.7 }); });
      });
      P.put(circle(174), { c: big ? '#eaf6ff' : m, h: .78, m: .6, s: 1 });
      P.put(circle(163), { c: '#070d28', h: .3, s: .5 });
      P.put(circle(148), { c: radial(256, 226, 20, 170, [[0, big ? '#1c3a63' : mix(m, '#0c1638', .8)], [1, '#080f2c']]), h: .22, s: .6 });
      // Frost, etched into the well, faint, and clear of the number.
      for (let i = 0; i < 6; i++) P.at(i * 60, 0, () => { for (const [y, w] of [[-104, 15], [-120, 22], [-134, 13]]) P.put(g => { g.moveTo(-w, y - w * .6); g.lineTo(0, y); g.lineTo(w, y - w * .6); }, { c: big ? '#7fb6e6' : mix(m, '#0c1638', .55), h: .3, line: 4, a: .8 }); P.put(g => { g.moveTo(0, -90); g.lineTo(0, -144); }, { c: big ? '#7fb6e6' : mix(m, '#0c1638', .55), h: .3, line: 4, a: .8 }); });
      // The light that goes round.
      const s = P.S; s.lineWidth = 9; s.strokeStyle = conic(0, big ? AUR.map((c, i) => [i / 6, c]) : [[0, rgba(m, 0)], [.3, rgba(m, .1)], [.5, '#5ef2c2'], [.62, '#7ff0ff'], [.76, '#b49cff'], [.8, rgba(m, 0)], [1, rgba(m, 0)]])(s); s.beginPath(); s.arc(256, 256, 155.500, 0, TAU); s.stroke();
    },
    side(P, v) {
      const big = v === 5, m = big ? '#dff3ff' : VC[v];
      P.put(g => g.rect(0, 0, 1440, 64), { c: big ? '#8db4da' : mix(m, '#0a1130', .5), h: .4, s: .4 });
      SIX.forEach((a, i) => { const x = a * 4, col = big ? AUR[i] : m, R = (x0, y0, w, h) => g => g.rect(x0, y0, w, h);
        P.put(R(x - 60, 6, 120, 52), { c: col, h: .7, s: 1 }); P.put(poly([[x - 60, 6], [x + 60, 6], [x + 38, 19], [x - 38, 19]]), { c: lite(col, .5), h: .75, s: 1 }); P.put(poly([[x - 60, 58], [x + 60, 58], [x + 38, 45], [x - 38, 45]]), { c: dim(col, .4), h: .75 }); P.put(R(x - 38, 19, 76, 26), { c: col, h: .95, s: 1 }); });
      for (const y of [0, 57]) P.put(g => g.rect(0, y, 1440, 7), { c: big ? '#f2faff' : m, h: .8, m: .5, s: .8 });
    },
    ink: v => ['#fff3e0', 0],
  },

  // ---------------- A fire seen from above: hot coals round a slice of log.
  campfire: {
    face(P, v) {
      const big = v === 5, m = big ? '#ff5a1f' : VC[v], r = seeded(17 + v * 7);
      P.put(circle(254), { c: '#120a0a', h: .1, s: .1 });
      P.put(band(172, 249), { c: big ? '#ff4a14' : lite(m, .12), h: .12, s: 0 });
      const n = 15; let a = r() * 20;
      for (let i = 0; i < n; i++) {
        const w = 360 / n, half = w / 2 - 1.1, pts = [], c = a + i * w, r0 = 178 + r() * 5, r1 = 243 + r() * 6;
        for (const [t, k] of [[-1, .15], [-.88, .85], [-.45, 1], [.25, 1.02], [.85, .9], [1, .3], [.8, 0], [0, -.03], [-.75, .02]]) pts.push(pol(c + half * t * (.93 + r() * .1), r0 + (r1 - r0) * k + (r() - .5) * 5));
        const [x, y] = pol(c, 210);
        P.put(poly(pts), { c: big ? radial(x, y, 2, 44, [[0, '#3a2a2a'], [.7, '#1c1416'], [1, '#0c0809']]) : radial(256, 256, 176, 250, [[0, lite(m, .5)], [.2, m], [.55, mix(m, '#1a1013', .72)], [.8, '#241a1f'], [1, mix(m, '#1a1013', .6)]]), h: .72, s: .12 });
        // Broken faces, each a little higher or lower, and flecks of ash.
        P.clip(poly(pts), () => {
          for (let j = 0; j < 5; j++) { const [x0, y0] = pol(c + (r() - .5) * w, 182 + r() * 58), q = 12 + r() * 14, e = r() * TAU, f = []; for (let k = 0; k < 5; k++) f.push([x0 + Math.cos(e + k * 1.25) * q * (.7 + r() * .6), y0 + Math.sin(e + k * 1.25) * q * (.7 + r() * .6)]); P.put(poly(f), { c: big ? '#4a3838' : (j % 2 ? '#6a5a60' : '#0c080b'), h: .6 + r() * .3, a: big ? .35 : .28, s: .15 }); }
          for (let j = 0; j < 12; j++) { const [x0, y0] = pol(c + (r() - .5) * w, 180 + r() * 64); P.put(circle(1.2 + r() * 1.8, x0, y0), { c: r() < .5 ? '#1a0f10' : '#e9dccf', a: .55, s: 0 }); }
        });
        P.put(poly(pts), { c: big ? '#ff6a20' : lite(m, .35), line: big ? 2.5 : 3.2, a: .8 });
        // The heart of each coal, which breathes.
        const g = P.G; g.fillStyle = radial(x, y, 0, 36, [[0, rgba(big ? '#ff8a3a' : lite(m, .6), big ? .5 : .75 * (.5 + r() * .5))], [1, rgba(m, 0)]])(g); g.beginPath(); poly(pts)(g); g.fill();
      }
      // The log, bark first.
      const wob = (k, amp, sd) => g => { const q = seeded(sd), ph = q() * 6; for (let t = 0; t <= 120; t++) { const u = t / 120 * TAU, d = k + Math.sin(u * 3 + ph) * amp + Math.sin(u * 7 + ph * 2) * amp * .5; g[t ? 'lineTo' : 'moveTo'](256 + Math.cos(u) * d, 256 + Math.sin(u) * d); } g.closePath(); };
      P.put(wob(177, 2, 3), { c: '#22120c', h: .62, s: .1 });
      P.put(wob(163, 2, 3), { c: radial(256, 236, 10, 175, big ? [[0, '#1c1010'], [1, '#0e0808']] : [[0, '#a5673a'], [.55, '#82492a'], [1, '#54290f']]), h: .5, s: .25 });
      if (!big) {
        [148, 131, 113, 94, 74].forEach((k, i) => P.put(wob(k, .6 + k * .016, 5 + i), { c: '#4a2412', h: .4, line: 4.5, a: .62 }));
        for (let i = 0; i < 7; i++) { const t = r() * 360, [x0, y0] = pol(t, 160), [x1, y1] = pol(t + 3, 160 - 24 - r() * 26); P.put(poly([[x0 - 3, y0 - 3], [x1, y1], [x0 + 3, y0 + 3]]), { c: '#2a130a', h: .2 }); }
      }
    },
    // Fire is its own light, so it goes on after.
    over(g, v, IMG, G) {
      const big = v === 5, m = VC[v], r = seeded(90 + v);
      if (big) {
        const F = 'M12 1.500C13.500 7 19.500 9.500 19 16C18.500 21 15.500 23 12 23C8 23 5 20.500 5 16C5 12.500 7.300 11 7.800 7.800C9.300 9 10.200 10.300 10.600 11.600C12.600 8.500 12.700 5 12 1.500Z';
        const at = (s, y) => { const q = new Path2D(); q.addPath(new Path2D(F), new DOMMatrix([s, 0, 0, s, 256 - 12 * s, y - 12 * s])); return q; };
        g.fillStyle = radial(256, 280, 20, 160, [[0, 'rgba(255,110,30,.75)'], [1, 'rgba(255,60,10,0)']])(g); g.beginPath(); circle(160)(g); g.fill();
        for (const [s, y, c] of [[14, 250, ['#ff5a1c', '#b3200c']], [11.6, 268, ['#ff9430', '#ff5a1c']], [8.8, 294, ['#ffd25a', '#ff9a2e']], [5.4, 330, ['#fff6cf', '#ffd45a']]]) { g.fillStyle = linear(0, y - 11 * s, 0, y + 11 * s, [[0, c[1]], [.7, c[0]], [1, c[0]]])(g); g.fill(at(s, y)); }
        G.fillStyle = 'rgba(255,200,90,.5)'; G.fill(at(8.8, 294)); G.fillStyle = radial(256, 290, 20, 160, [[0, 'rgba(255,120,30,.5)'], [1, 'rgba(255,60,10,0)']])(G); G.beginPath(); circle(160)(G); G.fill();
        return;
      }
      // The coals throw their colour on the wood.
      g.fillStyle = radial(256, 256, 96, 176, [[0, rgba(m, 0)], [1, rgba(m, .62)]])(g); g.beginPath(); circle(176)(g); g.fill();
      // One ring of fire, its tips blown the same way round.
      const n = 15, tips = Array.from({ length: n }, (_, i) => [i * 360 / n + r() * 7, (i % 3 ? 26 : 44) + r() * 14]);
      for (const [k, c0, c1] of [[1, m, m], [.66, lite(m, .5), m], [.26, lite(m, .84), lite(m, .5)]]) for (const [x, on] of [[g, 1], [G, k < 1 ? .32 : .3]]) {
        x.save(); x.globalAlpha = on; x.fillStyle = radial(256, 256, 176 - 52 * k, 182, [[0, c1], [1, c0]])(x); x.beginPath(); x.arc(256, 256, 186, 0, TAU);
        tips.forEach(([a, len], i) => { const w = 360 / n, b = 180 - 9 * k, L = len * k, q = (da, d) => pol(a + da, b - d); if (!i) x.moveTo(...q(0, 0)); else x.lineTo(...q(0, 0)); x.bezierCurveTo(...q(w * .42, L * .12), ...q(w * .62, L * .5), ...q(w * 1.02, L)); x.bezierCurveTo(...q(w * .86, L * .62), ...q(w * .92, L * .25), ...pol(tips[(i + 1) % n][0] + (i === n - 1 ? 360 : 0), b)); });
        x.closePath(); x.fill('evenodd'); x.restore();
      }
      for (let i = 0; i < 9; i++) { const [x, y] = pol(r() * 360, 118 + r() * 26); for (const q of [g, G]) { q.fillStyle = lite(m, .6); q.beginPath(); q.arc(x, y, 1.6 + r() * 1.8, 0, TAU); q.fill(); } }
    },
    side(P, v) {
      const big = v === 5, m = big ? '#ff5a1f' : VC[v], r = seeded(5 + v); P.put(g => g.rect(0, 0, 1440, 64), { c: big ? '#ff4a14' : lite(m, .2), h: .1 });
      let x = 0; while (x < 1440) { const w = Math.min(1440 - x, 62 + r() * 40), W = 1440 - x - w < 50 ? 1440 - x : w, cx = x + W / 2; P.put(poly([[x + 4, 14 + r() * 8], [x + 14, 4 + r() * 4], [x + W - 14, 3 + r() * 5], [x + W - 4, 16 + r() * 8], [x + W - 5, 48], [x + W - 16, 60 - r() * 4], [x + 14, 61 - r() * 4], [x + 4, 46]]), { c: big ? radial(cx, 28, 4, 60, [[0, '#3a2a2a'], [1, '#100a0b']]) : linear(0, 0, 0, 64, [[0, mix(m, '#1a1013', .55)], [.45, mix(m, '#1a1013', .35)], [1, lite(m, .15)]]), h: .8, s: .15 }); x += W; }
    },
    ink: v => v === 5 ? ['#fffdf2', .03, '#3a0a04'] : ['#fff6e2', 0, '#2a130a'],
  },

  // ---------------- A dragon lies curled round the rim, its tail under its chin.
  dragon_keep: {
    face(P, v) {
      const big = v === 5, m = big ? '#3a2630' : VC[v];
      P.put(circle(254), { c: big ? '#0c080c' : dim(m, .72), h: .15, s: .3 });
      if (big) return this.eye(P);
      P.put(band(170, 250), { c: dim(m, .82), h: .12, s: .2 });
      const HEAD = -62, from = HEAD - 8, len = 318; // the body runs back from the neck
      const thick = t => t < .62 ? 1 : 1 - Math.pow((t - .62) / .38, 1.3) * .62;
      const mid = 213, half = 33;
      const body = grow => g => { const N = 90; for (let i = 0; i <= N; i++) { const t = i / N; g[i ? 'lineTo' : 'moveTo'](...pol(from - t * len, mid + half * thick(t) + grow)); } for (let i = N; i >= 0; i--) { const t = i / N; g.lineTo(...pol(from - t * len, mid - half * thick(t) - grow)); } g.closePath(); };
      P.put(body(4), { c: '#0b0912', h: .3, s: 0 });
      P.put(body(0), { c: dim(m, .5), h: .55, s: .3 });
      // Scales overlap away from the head: laid from the tail forward.
      const rows = 4, n = 50;
      for (let i = n; i >= 0; i--) for (let k = 0; k < rows; k++) {
        const t = (i + (k % 2) * .5) / n; if (t > 1) continue; const th = thick(t), a = from - t * len, rr = mid + (k - 1.500) * 16.5 * th, s = 13.500 * (.35 + .65 * th), tone = [lite(m, .3), m, m, dim(m, .16)][3 - k];
        const [cx, cy] = pol(a, rr);
        P.within(g => { g.translate(cx, cy); g.rotate((a - 90) * D2R); }, () => {
          const sc = q => g => { g.moveTo(-s * .5 * q, -s * .78 * q); g.quadraticCurveTo(s * 1.0 * q, -s * .8 * q, s * 1.7 * q, 0); g.quadraticCurveTo(s * 1.0 * q, s * .8 * q, -s * .5 * q, s * .78 * q); g.closePath(); };
          P.put(sc(1.12), { c: dim(m, .72), h: .5, s: .2 });
          P.put(sc(.95), { c: linear(-s * .5, 0, s * 1.6, 0, [[0, dim(m, .42)], [.45, tone], [1, lite(tone, .3)]]), h: linear(-s * .5, 0, s * 1.6, 0, [[0, .5], [1, .92]]), s: .85 });
        });
      }
      // Spikes along the back.
      for (let i = 1; i < 25; i++) { const t = i / 26, th = thick(t), a = from - t * len, o = mid + half * th - 5; P.put(poly([pol(a + 3.4, o), pol(a - 5.500, o + 4 + 11 * th), pol(a - 3.4, o)]), { c: '#fbe9c4', h: .95, s: .8 }); }
      // The keep's floor: hammered iron in a brass ring.
      P.put(circle(174), { c: '#0b0912', h: .3 }); P.put(circle(170), { c: GOLD, h: .8, m: 1, s: 1 }); P.put(circle(157), { c: '#12101a', h: .3 });
      P.put(circle(154), { c: radial(256, 220, 10, 165, [[0, '#3c4153'], [1, '#1d1f2b']]), h: .5, m: .25, s: .6 });
      const r = seeded(41); for (let i = 0; i < 90; i++) { const d = Math.sqrt((i + .5) / 90) * 140, [x, y] = pol(i * 137.508, d), q = 15 + r() * 4; P.put(circle(q, x, y), { h: radial(x, y, 0, q, [[0, .46], [.7, .49], [1, .51]]), a: .8 }); }
      // The head, seen from above, resting on the ring.
      const [hx, hy] = pol(HEAD + 6, 208);
      P.within(g => { g.translate(hx, hy); g.rotate((HEAD + 6 + 90 + 9) * D2R); g.scale(1.28, 1.28); }, () => {
        const horn = s => g => { g.moveTo(-8, s * 14); g.bezierCurveTo(-26, s * 26, -46, s * 28, -62, s * 20); g.bezierCurveTo(-46, s * 21, -30, s * 14, -18, s * 5); g.closePath(); };
        for (const s of [1, -1]) { P.put(horn(s), { c: '#0b0912', h: .7, line: 6 }); P.put(horn(s), { c: linear(-8, 0, -62, 0, [[0, '#c99a5a'], [1, '#fff0cf']]), h: .92, s: .9 }); }
        const skull = g => { g.moveTo(-22, 0); g.bezierCurveTo(-22, -16, -12, -25, 4, -24); g.bezierCurveTo(16, -23, 20, -15, 32, -13); g.bezierCurveTo(46, -12, 54, -8, 54, 0); g.bezierCurveTo(54, 8, 46, 12, 32, 13); g.bezierCurveTo(20, 15, 16, 23, 4, 24); g.bezierCurveTo(-12, 25, -22, 16, -22, 0); g.closePath(); };
        P.put(skull, { c: '#0b0912', h: .7, line: 8 }); P.put(skull, { c: linear(0, -24, 0, 24, [[0, lite(m, .35)], [.5, m], [1, dim(m, .3)]]), h: .86, s: .9 });
        P.put(g => { g.moveTo(-18, 0); g.quadraticCurveTo(10, -11, 46, -3); g.lineTo(46, 3); g.quadraticCurveTo(10, 11, -18, 0); }, { c: lite(m, .42), h: 1, s: .9 });
        for (const s of [1, -1]) {
          P.put(g => { g.moveTo(-6, s * 12); g.quadraticCurveTo(8, s * 25, 24, s * 13); g.quadraticCurveTo(10, s * 13, -6, s * 12); }, { c: dim(m, .62), h: .7 });
          const eye = g => { g.moveTo(0, s * 13.500); g.quadraticCurveTo(10, s * 22, 20, s * 13.500); g.quadraticCurveTo(10, s * 11.500, 0, s * 13.500); };
          P.put(eye, { c: '#ffe26a', h: .8, s: 1 }); P.put(g => { g.moveTo(9, s * 12.500); g.lineTo(11, s * 18); }, { c: '#1a0a0a', line: 2.600, h: .8 });
          P.G.fillStyle = '#ffd23a'; P.G.shadowColor = '#ffb020'; P.G.shadowBlur = 26 * P.k; P.G.beginPath(); eye(P.G); P.G.fill(); P.G.fill(); P.G.shadowBlur = 0;
          P.put(circle(2.2, 46, s * 5), { c: '#0b0912', h: .5 });
        }
      });
      const s = P.S; s.fillStyle = conic(0, [[0, 'rgba(255,255,255,0)'], [.36, 'rgba(255,255,255,0)'], [.5, 'rgba(255,245,215,.42)'], [.56, 'rgba(255,255,255,0)'], [1, 'rgba(255,255,255,0)']])(s); s.beginPath(); band(181, 246)(s); s.fill();
    },
    // The big one: the dragon's eye, open, with the number in its pupil.
    eye(P) {
      const n = 34; for (const [k, rr, s] of [[0, 236, 22], [1, 214, 21], [2, 192, 19]]) for (let i = 0; i < n; i++) P.at((i + k * .5) * 360 / n, rr, () => { const sc = q => g => { g.moveTo(-s * .8 * q, -s * .7); g.quadraticCurveTo(-s * .85 * q, s * .6 * q, 0, s * 1.25 * q); g.quadraticCurveTo(s * .85 * q, s * .6 * q, s * .8 * q, -s * .7); g.closePath(); }; P.put(sc(1.08), { c: '#07050a', h: .3 }); P.put(sc(.94), { c: linear(0, -s, 0, s * 1.2, [[0, '#17131c'], [.6, '#3b2c38'], [1, k === 2 ? '#d23a40' : k ? '#96303c' : '#6a2c3a']]), h: linear(0, -s, 0, s * 1.2, [[0, .4], [1, .9]]), s: .9 }); });
      P.put(circle(172), { c: '#07050a', h: .3 }); P.put(circle(166), { c: radial(256, 256, 60, 166, [[0, '#ffd45a'], [.3, '#ff7a26'], [.68, '#d01f2a'], [1, '#4a0714']]), h: radial(256, 256, 40, 166, [[0, .8], [1, .4]]), s: .5 });
      const r = seeded(3); for (let i = 0; i < 190; i++) { const a = r() * 360, k0 = 60 + r() * 40, k1 = 110 + r() * 52; P.put(g => { g.moveTo(...pol(a, k0)); g.lineTo(...pol(a + (r() - .5) * 5, k1)); }, { c: r() < .5 ? '#ffc04a' : '#6a0a18', line: 2.500, a: .45 }); }
      P.put(g => { g.moveTo(256, 88); g.quadraticCurveTo(410, 256, 256, 424); g.quadraticCurveTo(102, 256, 256, 88); }, { c: '#07050a', h: .5, s: .2 });
      P.put(g => g.ellipse(196, 166, 24, 13, -.7, 0, TAU), { c: '#fff4e0', a: .8 });
      const g = P.G; g.fillStyle = radial(256, 256, 60, 168, [[0, 'rgba(255,190,60,.5)'], [.6, 'rgba(255,60,40,.45)'], [1, 'rgba(255,30,40,0)']])(g); g.beginPath(); circle(168)(g); g.fill(); g.globalCompositeOperation = 'destination-out'; g.beginPath(); g.moveTo(256, 88); g.quadraticCurveTo(410, 256, 256, 424); g.quadraticCurveTo(102, 256, 256, 88); g.fill(); g.globalCompositeOperation = 'source-over';
    },
    side(P, v) {
      const big = v === 5, m = big ? '#4a3c4c' : VC[v]; P.put(g => g.rect(0, 0, 1440, 64), { c: dim(m, .75), h: .1 });
      const s = 17; for (let k = 0; k < 4; k++) for (let i = -1; i < 49; i++) { const x = i * 30 + (k % 2) * 15, y = k * 17 + 2; P.within(g => g.translate(x, y), () => { const sc = q => g => { g.moveTo(-s * .5, -s * q); g.quadraticCurveTo(s, -s * .9 * q, s * 1.7 * q, 0); g.quadraticCurveTo(s, s * .9 * q, -s * .5, s * q); g.closePath(); }; P.put(sc(1.1), { c: dim(m, .72), h: .4 }); P.put(sc(.92), { c: linear(-s * .4, 0, s * 1.6, 0, [[0, dim(m, .4)], [.5, m], [1, big ? '#b03540' : lite(m, .35)]]), h: linear(-s * .4, 0, s * 1.6, 0, [[0, .45], [1, .95]]), s: .8 }); }); }
    },
    ink: v => v === 5 ? ['#ffe9a8', 0, '#07050a'] : ['#fff0cc', 0, '#14121c'],
  },

  // ---------------- Royal chips: gold rope, enamel, and a buddy holding court.
  buddy_court: {
    who: ['bear1', 'penguin1', 'fox1', 'hare1', 'owl1', 'walrus'],
    face(P, v) {
      const big = v === 5, m = big ? '#1a1626' : VC[v];
      P.put(circle(254), { c: '#6d4710', h: .3, m: .8, s: .6 });
      // Rope.
      for (let i = 0; i < 64; i++) P.at(i * 360 / 64, 243, () => P.put(g => g.ellipse(0, 0, 14, 7.500, .75, 0, TAU), { c: GOLD, h: radial(0, 0, 0, 13, [[0, 1], [1, .4]]), m: .9, s: 1 }));
      P.put(circle(232), { c: '#4a2f0a', h: .25 });
      P.put(circle(229), { c: radial(256, 200, 100, 260, [[0, big ? '#2b2440' : lite(m, .18)], [1, big ? '#0f0c18' : dim(m, .12)]]), h: .5, s: .9 });
      // Rays pressed into the enamel.
      for (let i = 0; i < 48; i++) P.put(wedge(i * 7.500, 1.7, 170, 226), { c: big ? '#3a3154' : lite(m, .28), h: .54, a: .55, s: .9 });
      for (const a of [30, 90, 150, 210, 330, 270]) P.at(a, 203, () => { const crown = a === 270; if (a === 270) return; P.icon(PAW, 0, 0, 2.15, { c: '#4a2f0a', h: .4, line: 6 }); P.icon(PAW, 0, 0, 2.15, { c: GOLD, h: .85, m: 1, s: 1 }); });
      P.put(circle(178), { c: '#4a2f0a', h: .3 }); P.put(circle(175), { c: GOLD, h: .9, m: 1, s: 1 }); P.put(circle(164), { c: '#4a2f0a', h: .4 });
      P.put(circle(161), { c: big ? radial(256, 210, 10, 170, [[0, '#d2384c'], [1, '#6a1026']]) : radial(256, 200, 10, 180, [[0, '#fffdf4'], [1, mix(m, '#fff3dc', .55)]]), h: .45, s: .3 });
      P.clip(circle(161), () => { for (let i = 0; i < 24; i++) P.put(g => { g.moveTo(256, 250); g.lineTo(...pol(i * 15, 200)); g.lineTo(...pol(i * 15 + 7.500, 200)); g.closePath(); }, { c: big ? '#f0b63e' : m, a: big ? .2 : .2 }); });
    },
    // The buddy and the sash go on after the light: they have their own.
    over(g, v, IMG) {
      const im = IMG[this.who[v]], big = v === 5, m = big ? '#1a1626' : VC[v]; if (im) {
        const [w, top, dx] = this.fit[this.who[v]], k = w / im.width; g.save(); g.beginPath(); g.rect(60, 0, 392, 262); g.arc(256, 256, 160, .02, Math.PI - .02); g.closePath(); g.clip();
        g.shadowColor = 'rgba(10,8,30,.55)'; g.shadowBlur = 14; g.shadowOffsetY = 5; g.drawImage(im, 256 - w / 2 + (dx || 0), top, w, im.height * k); g.restore(); }
    },
    sash(P, v) {
      const big = v === 5, m = big ? '#1a1626' : VC[v], y = 335, sash = d => g => { g.moveTo(92 - d, y - 54 - d); g.quadraticCurveTo(256, y - 34 - d, 420 + d, y - 54 - d); g.lineTo(420 + d, y + 44 + d); g.quadraticCurveTo(256, y + 72 + d, 92 - d, y + 44 + d); g.closePath(); };
      P.clip(circle(176), () => { P.put(sash(12), { c: '#4a2f0a', h: .5 }); P.put(sash(9), { c: GOLD, h: .95, m: 1, s: 1 }); P.put(sash(0), { c: big ? '#14101e' : linear(0, y - 50, 0, y + 60, [[0, mix(m, '#120f28', .72)], [1, mix(m, '#120f28', .86)]]), h: .6, s: .5 }); });
    },
    // How wide each is drawn, how far down it starts, and how far it is moved sideways.
    fit: { bear1: [230, 66, 0], penguin1: [262, 74, 0], fox1: [262, 58, -22], hare1: [205, 50, -8], owl1: [235, 74, 0], walrus: [330, 70, -14] },
    side(P, v) {
      const big = v === 5, m = big ? '#231d33' : VC[v]; P.put(g => g.rect(0, 0, 1440, 64), { c: m, h: .4, s: .6 });
      for (const y of [6, 58]) for (let x = -10; x < 1450; x += 20) P.put(g => g.ellipse(x, y, 13, 6.500, .5, 0, TAU), { c: GOLD, h: radial(x, y, 0, 12, [[0, 1], [1, .5]]), m: .9, s: 1 });
      for (const a of SIX) { P.icon(PAW, a * 4, 31, 1.7, { c: GOLD, h: .9, m: .9, s: 1 }); }
    },
    ink: v => ['#fff6e2', .155],
  },
};
