// The big chip of every set: matte black, with a knurled edge, and the set's own
// thing on it in the set's own light. Only Tactical's is drawn in sets2.js.
const COAL = '#0d0e11', RED = '#ff4350';
// The black body they share: a gripping edge round a flat, grained disc.
const matte = (P, seed = 7) => {
  P.put(circle(254), { c: '#08090b', h: .25, s: .2 });
  for (let i = 0; i < 96; i++) P.put(wedge(i * 3.75, 1.15, 238, 253), { c: '#2c2e34', h: .7, s: .3 });
  P.put(circle(240), { c: '#060708', h: .35 }); P.put(circle(236), { c: '#17181c', h: .66, s: .2 });
  grain(P, seed, 700, 160, 235, '#3b3d45', .69, .3, 2.2);
};
const glow = (P, trace, c, w, a = 1) => { P.put(trace, { c, h: .74, line: w, s: .2 }); for (const [k, q] of [[4, .16], [2.2, .3], [1, .6]]) { const g = P.G; g.strokeStyle = rgba(c, q * a); g.lineWidth = w * k; g.beginPath(); trace(g); g.stroke(); } };
// Ridges round a black side, `gap` apart.
const ridges = (P, gap = 15) => { P.put(g => g.rect(0, 0, 1440, 64), { c: '#08090b', h: .25 }); for (let x = 0; x < 1440; x += gap) P.put(g => g.rect(x + 1.5, 4, gap - 4, 56), { c: '#26282d', h: .7, s: .25 }); };

const BLACK = {
  // Black ice: the same cut stones, with red light under them.
  standard: {
    face(P) {
      matte(P);
      SIX.forEach(a => {
        const w = 14, r0 = 178, r1 = 233, o = (da, r) => pol(a + da, r), i0 = r0 + 13, i1 = r1 - 12, iw = 8.5;
        P.put(wedge(a, w + 1.6, r0 - 4, r1 + 3), { c: '#050607', h: .3 });
        for (const [pts, c] of [[[o(-w, r1), o(w, r1), o(iw, i1), o(-iw, i1)], '#4a4d58'], [[o(-w, r0), o(-w, r1), o(-iw, i1), o(-iw, i0)], '#30323a'], [[o(w, r0), o(w, r1), o(iw, i1), o(iw, i0)], '#15161a'], [[o(-w, r0), o(w, r0), o(iw, i0), o(-iw, i0)], '#0c0d10']]) P.put(poly(pts), { c, h: .8, s: .8 });
        P.put(wedge(a, iw, i0, i1), { c: '#1d1e24', h: .95, s: .8 });
        P.put(poly([o(-iw, i1), o(1, i1), o(-iw + 3, i0), o(-iw, i0)]), { c: '#5b5f6c', a: .45, s: .8 });
        glow(P, wedge(a, iw, i0, i1), RED, 6);
        P.at(a + 30, 206, () => { P.icon(MARK[1][0], 0, 0, 2, { c: '#050607', h: .4, line: 9 }); P.icon(MARK[1][0], 0, 0, 2, { c: RED, h: .6, s: .2, line: 6 }); });
      });
      P.put(circle(175), { c: '#050607', h: .3 }); P.put(circle(171), { c: '#33353d', h: .85, s: .5 }); P.put(circle(159), { c: '#050607', h: .3 });
      glow(P, circle(155), RED, 9);
      P.put(circle(149), { c: radial(256, 236, 10, 150, [[0, '#16171b'], [1, '#090a0c']]), h: .25, s: .3 });
      for (let i = 0; i < 6; i++) P.at(i * 60, 0, () => { for (const [y, w] of [[-104, 15], [-120, 22], [-134, 13]]) P.put(g => { g.moveTo(-w, y - w * .6); g.lineTo(0, y); g.lineTo(w, y - w * .6); }, { c: '#6b2028', h: .34, line: 4 }); P.put(g => { g.moveTo(0, -92); g.lineTo(0, -144); }, { c: '#6b2028', h: .34, line: 4 }); });
      const s = P.S; s.lineWidth = 7; s.strokeStyle = conic(0, [[0, rgba(RED, 0)], [.4, rgba(RED, .1)], [.62, '#ff8a80'], [.68, rgba(RED, 0)], [1, rgba(RED, 0)]])(s); s.beginPath(); s.arc(256, 256, 155, 0, TAU); s.stroke();
    },
    side(P) { ridges(P); for (const a of SIX) { const x = a * 4; P.put(g => g.rect(x - 58, 0, 116, 64), { c: '#050607', h: .3 }); P.put(g => g.rect(x - 52, 5, 104, 54), { c: '#2c2e35', h: .8, s: .7 }); P.put(g => g.rect(x - 34, 18, 68, 28), { c: RED, h: .95, line: 5, s: .3 }); } },
  },

  // The fire burnt down: black coals, the heat only in the cracks, one low flame.
  campfire: {
    face(P) {
      matte(P); const r = seeded(52); P.put(band(168, 236), { c: '#c23a0c', h: .12, s: 0 });
      const n = 13; let a = 4;
      for (let i = 0; i < n; i++) {
        const w = 360 / n, half = w / 2 - .5, c = a + i * w, r0 = 172 + r() * 3, r1 = 231 + r() * 4, pts = [];
        for (const [t, k] of [[-1, .1], [-.95, .9], [-.5, 1], [.25, 1.01], [.9, .93], [1, .2], [.8, 0], [0, -.03], [-.75, .02]]) pts.push(pol(c + half * t * (.95 + r() * .06), r0 + (r1 - r0) * k + (r() - .5) * 4));
        P.put(poly(pts), { c: '#141315', h: .72, s: .12 });
        P.clip(poly(pts), () => { for (let j = 0; j < 7; j++) { const [x, y] = pol(c + (r() - .5) * w, 176 + r() * 56), q = 10 + r() * 14, e = r() * TAU, f = []; for (let k = 0; k < 5; k++) f.push([x + Math.cos(e + k * 1.25) * q * (.7 + r() * .6), y + Math.sin(e + k * 1.25) * q * (.7 + r() * .6)]); P.put(poly(f), { c: j % 2 ? '#2e2c30' : '#08080a', h: .55 + r() * .35, a: .6, s: .15 }); } });
        // Its edges still glow, and a few sparks sit in the ash.
        P.put(poly(pts), { c: '#e2541a', h: null, line: 2.6, a: .75 }); P.G.strokeStyle = 'rgba(255,110,30,.4)'; P.G.lineWidth = 6; P.G.beginPath(); poly(pts)(P.G); P.G.stroke();
        for (let j = 0; j < 4; j++) { const [x, y] = pol(c + (r() - .5) * w * .7, 180 + r() * 46), q = 1.6 + r() * 2; P.put(circle(q, x, y), { c: '#ff8a34', h: .6 }); P.G.fillStyle = 'rgba(255,140,50,.8)'; P.G.beginPath(); circle(q * 1.5, x, y)(P.G); P.G.fill(); }
      }
      P.G.strokeStyle = 'rgba(255,96,24,.55)'; P.G.lineWidth = 7; P.G.beginPath(); circle(170)(P.G); P.G.stroke();
      P.put(circle(171), { c: '#08080a', h: .4 }); P.put(circle(168), { c: '#26252a', h: .8, s: .4 }); P.put(circle(158), { c: '#060607', h: .3 }); P.put(circle(155), { c: '#0c0b0d', h: .28, s: .2 });
    },
    over(g, v, IMG, G) {
      const F = 'M12 1.500C13.500 7 19.500 9.500 19 16C18.500 21 15.500 23 12 23C8 23 5 20.500 5 16C5 12.500 7.300 11 7.800 7.800C9.300 9 10.200 10.300 10.600 11.600C12.600 8.500 12.700 5 12 1.500Z';
      const at = (s, y) => { const q = new Path2D(); q.addPath(new Path2D(F), new DOMMatrix([s, 0, 0, s, 256 - 12 * s, y - 12 * s])); return q; };
      g.fillStyle = radial(256, 320, 10, 150, [[0, 'rgba(255,90,20,.45)'], [1, 'rgba(255,60,10,0)']])(g); g.beginPath(); circle(154)(g); g.fill();
      g.lineJoin = 'round';
      for (const [s, y, c, l] of [[12.6, 250, '#160b0a', '#ff6a1c'], [9.2, 280, '#32100a', '#c8380f'], [5.8, 318, '#7e220a', '#ff9a3a']]) { const p = at(s, y); g.fillStyle = c; g.fill(p); g.strokeStyle = l; g.lineWidth = 6; g.stroke(p); G.strokeStyle = rgba(l, .55); G.lineWidth = 12; G.stroke(p); }
    },
    side(P) { const r = seeded(9); P.put(g => g.rect(0, 0, 1440, 64), { c: '#d8440f', h: .1 }); let x = 0; while (x < 1440) { let w = Math.min(1440 - x, 62 + r() * 40); if (1440 - x - w < 50) w = 1440 - x; P.put(poly([[x + 2, 10 + r() * 6], [x + 10, 2], [x + w - 10, 2], [x + w - 2, 12 + r() * 6], [x + w - 3, 50], [x + w - 11, 62], [x + 10, 62], [x + 2, 50]]), { c: radial(x + w / 2, 26, 4, 60, [[0, '#2c2a2e'], [1, '#0b0a0c']]), h: .8, s: .15 }); x += w; } },
  },

  // The same blocks switched off, but for one row in every colour.
  eight_bit: {
    face(P) {
      const u = 16, r = seeded(65), g = P.G; P.put(circle(254), { c: '#050608', h: .05, s: .1 });
      for (let y = 0; y < 32; y++) for (let x = 0; x < 32; x++) {
        const X = x * u + 8 - 256, Y = y * u + 8 - 256, d = Math.hypot(X, Y); if (d > 249 || d < 160) continue;
        const ang = Math.atan2(Y, X) / D2R, turn = Math.round(ang / 9), on = d < 178, notch = d > 232 && (x + y) % 2, stud = d > 200 && d < 218 && turn % 5 === 0;
        const c = on || stud ? spectrum(Math.round(ang / 15) * 15 + 200) : notch ? '#0b0c0f' : ['#1b1c21', '#222329', '#16171b'][Math.floor(r() * 3)];
        P.put(q => q.rect(x * u + .8, y * u + .8, u - 1.6, u - 1.6), { c, h: (notch ? .42 : .72) + r() * .1, s: .3 });
        if (on || stud) { g.fillStyle = rgba(c, .6); g.fillRect(x * u - 1, y * u - 1, u + 2, u + 2); }
      }
      const sc = q => { for (let y = -20; y < 20; y++) for (let x = -20; x < 20; x++) if (Math.hypot(x + .5, y + .5) < 20.2) q.rect(256 + x * 8, 256 + y * 8, 8.4, 8.4); };
      P.put(sc, { c: '#050608', h: .3 }); P.clip(sc, () => { P.put(circle(152), { c: radial(256, 236, 10, 160, [[0, '#17181d'], [1, '#08090b']]), h: .28, s: .4 }); for (let y = 100; y < 416; y += 8) P.put(q => q.rect(90, y, 340, 3), { c: '#000', a: .3 }); });
    },
    side(P) { P.put(g => g.rect(0, 0, 1440, 64), { c: '#050608', h: .1 }); for (let y = 0; y < 4; y++) for (let x = 0; x < 90; x++) { const lit = y === 1 && x % 5 < 3, dark = ((x >> 1) + (y >> 1)) & 1; P.put(g => g.rect(x * 16 + .8, y * 16 + .8, 14.4, 14.4), { c: lit ? spectrum(Math.round(x * 4 / 15) * 15 + 200) : dark ? '#121317' : '#23242a', h: dark && !lit ? .5 : .85, s: .3 }); } },
  },

  // The wheel, blacked out: neon is all that shows of it at night.
  night_drive: {
    face(P) {
      const PINK = '#ff4fb0', CYAN = '#4fe3ff';
      P.put(circle(254), { c: '#050508', h: .3, s: .3 }); for (let i = 0; i < 48; i++) P.put(wedge(i * 7.5, 2.7, 232, 254), { c: '#24252b', h: .75, s: .3 });
      P.put(circle(233), { c: '#131418', h: .8, s: .3 }); P.put(circle(203), { c: '#0b0b0e', h: .7 });
      P.put(circle(197), { c: '#2f3038', h: .95, m: .25, s: .6 }); P.put(circle(184), { c: '#050508', h: .15 });
      P.put(circle(150), { c: '#1a1b20', h: .25, m: .2, line: 40 }); for (let i = 0; i < 28; i++) P.at(i * 360 / 28, 150, () => P.put(circle(3.4, 0, (i % 2 - .5) * 20), { c: '#050508', h: .1 }));
      for (let i = 0; i < 5; i++) P.at(i * 72 - 90, 0, () => { for (const s of [1, -1]) { const sp = q => g => { g.moveTo(s * 10 - 9 * q, -84); g.lineTo(s * 10 + 9 * q, -84); g.lineTo(s * 31 + 8 * q, -186); g.lineTo(s * 31 - 8 * q, -186); g.closePath(); }; P.put(sp(1.45), { c: '#050508', h: .4 }); P.put(sp(1.1), { c: '#383a44', h: .95, m: .2, s: .6 }); P.put(g => { g.moveTo(s * 12, -112); g.lineTo(s * 30, -180); }, { c: CYAN, h: .97, line: 4 }); } });
      P.put(circle(112), { c: '#050508', h: .4 }); P.put(circle(107), { c: '#33353e', h: 1, m: .2, s: .6 }); P.put(circle(98), { c: '#0c0c10', h: .7, s: .3 });
    },
    over(g, v, IMG, G) { for (const q of [g, G]) for (const [k, c, l] of [[219, '#ff4fb0', '#ffd3ec'], [102, '#4fe3ff', '#d6f8ff']]) { q.strokeStyle = rgba(c, .38); q.lineWidth = 15; q.beginPath(); circle(k)(q); q.stroke(); q.strokeStyle = c; q.lineWidth = 6; q.beginPath(); circle(k)(q); q.stroke(); q.strokeStyle = l; q.lineWidth = 2.2; q.beginPath(); circle(k)(q); q.stroke(); } },
    side(P) { P.put(g => g.rect(0, 0, 1440, 64), { c: '#050508', h: .2 }); for (let x = 0; x < 1440; x += 30) for (const s of [0, 1]) P.put(poly(s ? [[x + 12, 37], [x + 32, 37], [x + 22, 63], [x + 2, 63]] : [[x + 2, 1], [x + 22, 1], [x + 32, 27], [x + 12, 27]]), { c: '#26272d', h: .85, s: .3 }); P.put(g => g.rect(0, 29, 1440, 6), { c: '#ff4fb0', h: .3 }); },
  },

  // The eye, nearly shut: black scales, and the fire behind the slit.
  dragon_keep: {
    face(P) {
      P.put(circle(254), { c: '#050506', h: .15, s: .2 }); const n = 34;
      const scale = (a, rr, s, tip) => P.at(a, rr, () => { const sc = q => g => { g.moveTo(-s * .8 * q, -s * .7); g.quadraticCurveTo(-s * .85 * q, s * .6 * q, 0, s * 1.25 * q); g.quadraticCurveTo(s * .85 * q, s * .6 * q, s * .8 * q, -s * .7); g.closePath(); }; P.put(sc(1.08), { c: '#040405', h: .3 }); P.put(sc(.94), { c: linear(0, -s, 0, s * 1.2, [[0, '#0f0f12'], [.7, '#2b2b31'], [1, tip]]), h: linear(0, -s, 0, s * 1.2, [[0, .4], [1, .9]]), s: .45 }); });
      for (const [k, rr, s] of [[0, 236, 22], [1, 214, 21], [2, 192, 19]]) for (let i = 0; i < n; i++) scale((i + k * .5) * 360 / n, rr, s, k === 2 ? '#a3222a' : '#3c3c44');
      P.put(circle(172), { c: '#040405', h: .3 });
      P.put(circle(166), { c: radial(256, 256, 70, 166, [[0, '#ffc648'], [.2, '#f2561c'], [.45, '#8e141c'], [.75, '#26080d'], [1, '#0a0507']]), h: radial(256, 256, 40, 166, [[0, .8], [1, .4]]), s: .35 });
      const r = seeded(3); for (let i = 0; i < 170; i++) { const a = r() * 360, k0 = 66 + r() * 34, k1 = 104 + r() * 44; P.put(g => { g.moveTo(...pol(a, k0)); g.lineTo(...pol(a + (r() - .5) * 5, k1)); }, { c: r() < .4 ? '#ff8a34' : '#12060a', line: 2.6, a: .5 }); }
      const slit = g => { g.moveTo(256, 88); g.quadraticCurveTo(410, 256, 256, 424); g.quadraticCurveTo(102, 256, 256, 88); };
      P.put(slit, { c: '#040405', h: .5, s: .2 }); P.put(slit, { c: '#ff8a34', h: .55, line: 4 });
      const g = P.G; g.fillStyle = radial(256, 256, 70, 150, [[0, 'rgba(255,190,60,.6)'], [.5, 'rgba(255,60,30,.4)'], [1, 'rgba(255,30,40,0)']])(g); g.beginPath(); circle(160)(g); g.fill(); g.globalCompositeOperation = 'destination-out'; g.fillStyle = '#000'; g.beginPath(); slit(g); g.fill(); g.globalCompositeOperation = 'source-over';
    },
    side(P) { P.put(g => g.rect(0, 0, 1440, 64), { c: '#040405', h: .1 }); const s = 17; for (let k = 0; k < 4; k++) for (let i = -1; i < 49; i++) P.within(g => g.translate(i * 30 + (k % 2) * 15, k * 17 + 2), () => { const sc = q => g => { g.moveTo(-s * .5, -s * q); g.quadraticCurveTo(s, -s * .9 * q, s * 1.7 * q, 0); g.quadraticCurveTo(s, s * .9 * q, -s * .5, s * q); g.closePath(); }; P.put(sc(1.1), { c: '#040405', h: .4 }); P.put(sc(.92), { c: linear(-s * .4, 0, s * 1.6, 0, [[0, '#0f0f12'], [.5, '#2b2b31'], [.85, k === 1 ? '#d8343a' : '#45454e']]), h: linear(-s * .4, 0, s * 1.6, 0, [[0, .45], [1, .95]]), s: .4 }); }); },
  },

  // One black diamond in black marble; the gold is only the lines.
  high_roller: {
    face(P) {
      matte(P); const r = seeded(215); P.put(circle(236), { c: GOLD, h: .8, line: 7, m: 1, s: 1 });
      P.clip(band(176, 233), () => {
        for (let i = 0; i < 50; i++) { const [x, y] = pol(r() * 360, 176 + r() * 58), q = 14 + r() * 30; P.put(g => g.ellipse(x, y, q, q * .35, r() * 3, 0, TAU), { c: r() < .5 ? '#3a3b43' : '#060608', a: .3, s: .4 }); }
        for (let i = 0; i < 11; i++) { let a = i * 360 / 11 + r() * 12, d = 172; const pts = [pol(a, d)]; while (d < 238) { a += (r() - .35) * 11; d += 7 + r() * 11; pts.push(pol(a, d)); } P.put(g => pts.forEach((p, j) => g[j ? 'lineTo' : 'moveTo'](...p)), { c: '#e9b84e', h: .68, line: 2.6, m: .8, s: 1 }); }
      });
      for (const a of SIX) { const [x, y] = pol(a, 205); NEW.high_roller.gem(P, x, y, 15, a); }
      P.put(circle(176), { c: '#060608', h: .35 }); P.put(circle(174), { c: GOLD, h: .95, m: 1, s: 1 }); P.put(circle(164), { c: '#060608', h: .4 });
      const tones = ['#3f424e', '#17181d', '#0a0a0d', '#2b2d36', '#060608', '#1f2027'], o = (a, k) => pol(a, 160 * k);
      P.put(circle(160), { c: '#101115', h: .5, s: .8 });
      const cut = (pts, c, h) => { P.put(poly(pts), { c, h, s: 1 }); P.put(poly(pts), { c: '#a9b0c4', line: 2.4, a: .75 }); };
      for (let i = 0; i < 16; i++) { const a = i * 22.5; cut([o(a, 1), o(a + 11.25, .8), o(a + 22.5, 1), o(a + 11.25, 1.02)], tones[(i * 5 + 1) % 6], .5); cut([o(a, 1), o(a + 11.25, .8), o(a, .66), o(a - 11.25, .8)], tones[(i * 7 + 3) % 6], .6); cut([o(a, .66), o(a + 11.25, .8), o(a + 22.5, .66)], tones[(i * 5 + 4) % 6], .7); }
      cut(Array.from({ length: 16 }, (_, i) => o(i * 22.5, .66)), linear(170, 160, 340, 350, [[0, '#26272f'], [.5, '#111216'], [1, '#08080a']]), .8);
      const g = P.G; SIX.forEach((a, i) => { const [x, y] = pol(a, 205); g.fillStyle = '#ffffff'; g.beginPath(); star4(x - 4, y - 5, i % 2 ? 26 : 34)(g); g.fill(); }); for (const a of [222, 40]) { const [x, y] = pol(a, 128); g.beginPath(); star4(x, y, 30)(g); g.fill(); }
    },
    side(P) { const r = seeded(14); P.put(g => g.rect(0, 0, 1440, 64), { c: linear(0, 0, 0, 64, [[0, '#26272d'], [1, '#0d0e11']]), h: .5, s: .5 }); for (let i = 0; i < 20; i++) { let x = 20 + r() * 1400, y = 0; const p = [[x, y]]; while (y < 64) { x += (r() - .5) * 34; y += 10 + r() * 12; p.push([x, y]); } P.put(g => p.forEach((q, j) => g[j ? 'lineTo' : 'moveTo'](...q)), { c: '#e9b84e', h: .6, line: 3, m: .8 }); } for (const a of SIX) NEW.high_roller.gem(P, a * 4, 32, 14, a); for (const y of [0, 59]) P.put(g => g.rect(0, y, 1440, 5), { c: GOLD, h: .95, m: 1, s: 1 }); },
  },

  // Mr. Walrus in black velvet, the gold down to a thread.
  buddy_court: {
    face(P) {
      P.put(circle(254), { c: '#08080a', h: .3, s: .3 });
      for (let i = 0; i < 64; i++) P.at(i * 360 / 64, 243, () => P.put(g => g.ellipse(0, 0, 14, 7.5, .75, 0, TAU), { c: '#34343c', h: radial(0, 0, 0, 13, [[0, 1], [1, .4]]), s: .4 }));
      P.put(circle(232), { c: GOLD, h: .5, m: .9, s: 1 }); P.put(circle(228), { c: '#121216', h: .5, s: .2 });
      for (let i = 0; i < 48; i++) P.put(wedge(i * 7.5, 1.9, 178, 225), { c: '#26262d', h: .58, a: .8, s: .2 });
      for (const a of [30, 90, 150, 210, 330]) P.at(a, 203, () => { P.icon(PAW, 0, 0, 2.15, { c: '#050506', h: .4, line: 7 }); P.icon(PAW, 0, 0, 2.15, { c: GOLD, h: .85, m: 1, s: 1 }); });
      P.put(circle(177), { c: '#050506', h: .3 }); P.put(circle(173), { c: GOLD, h: .9, m: 1, s: 1 }); P.put(circle(165), { c: '#050506', h: .4 });
      P.put(circle(162), { c: radial(256, 190, 10, 170, [[0, '#2c2b33'], [1, '#0a0a0c']]), h: .45, s: .2 });
      P.clip(circle(162), () => { for (let i = 0; i < 24; i++) P.put(g => { g.moveTo(256, 250); g.lineTo(...pol(i * 15, 200)); g.lineTo(...pol(i * 15 + 5, 200)); g.closePath(); }, { c: GOLD, a: .3 }); });
    },
    // The whole of him, hat to tusks: no number is ever written on this one.
    over(g, v, IMG) { const im = IMG.walrus, k = 316 / im.height * 1.1; g.save(); g.beginPath(); circle(162)(g); g.clip(); g.drawImage(im, 256 - im.width * k / 2, 104, im.width * k, im.height * k); g.restore(); },
    sash() {},
    side(P) { P.put(g => g.rect(0, 0, 1440, 64), { c: '#17171b', h: .4, s: .2 }); for (const y of [6, 58]) for (let i = 0; i < 73; i++) P.put(g => g.ellipse(i * 20 - 10, y, 13, 6.5, .5, 0, TAU), { c: i % 9 ? '#2f2f37' : GOLD, h: radial(i * 20 - 10, y, 0, 12, [[0, 1], [1, .5]]), m: i % 9 ? 0 : .9, s: .5 }); for (const a of SIX) P.icon(PAW, a * 4, 31, 1.7, { c: GOLD, h: .9, m: .9, s: 1 }); },
  },
};
for (const set in BLACK) for (const own of [NEW[set], NEW[set].small]) if (own) for (const part of ['face', 'side', 'over', 'sash']) {
  const before = own[part], black = BLACK[set][part];
  if (black) own[part] = function (...with_) { return with_[1] === 5 ? black.call(this, ...with_) : before && before.apply(this, with_); };
}
