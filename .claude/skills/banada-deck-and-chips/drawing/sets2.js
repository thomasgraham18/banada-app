// Loot, 9 by 9: slime, gem, key, heart, potion and, for the special coin, a crown.
// # dark line, m colour, l light, d shade, w white.
const LOOT = [
  ['.........', '...###...', '..#lmm#..', '.#lmmmm#.', '#lw#m#mm#', '#mm#m#md#', '#mmmmmdd#', '#dddddd##', '.#######.'],
  ['.........', '..#####..', '.#wlmmd#.', '#wllmmdd#', '#########', '.#lmmmd#.', '..#lmd#..', '...#m#...', '....#....'],
  ['..####...', '.#wlmm#..', '.#l##m#..', '.#m##d#..', '.#mmdd#..', '..##m#...', '...#mm##.', '...#mmmd#', '....####.'],
  ['.........', '.##...##.', '#wl#.#mm#', '#wlm#mmd#', '#lmmmmmd#', '.#mmmmd#.', '..#mmd#..', '...#d#...', '....#....'],
  ['..#####..', '..#lwl#..', '...#w#...', '...#w#...', '..#w.w#..', '.#wmmmm#.', '#lmmmmmd#', '#mlmmmdd#', '.#######.'],
];
const spectrum = a => { const h = (a % 360 + 360) % 360; const f = n => { const k = (n + h / 30) % 12; return Math.round(255 * (.62 - .38 * Math.max(-1, Math.min(k - 3, 9 - k, 1)))).toString(16).padStart(2, '0'); }; return '#' + f(0) + f(8) + f(4); };
const star4 = (x, y, s) => g => { for (let i = 0; i < 8; i++) { const t = i * Math.PI / 4, d = i % 2 ? s * .13 : s; g[i ? 'lineTo' : 'moveTo'](x + Math.cos(t) * d, y + Math.sin(t) * d); } g.closePath(); };

Object.assign(NEW, {
  // ---------------- Built of little blocks round an old screen, with loot on the rim.
  eight_bit: {
    face(P, v) {
      const big = v === 5, u = 16, m = big ? '#ffffff' : VC[v], r = seeded(60 + v);
      P.put(circle(254), { c: '#04050c', h: .05, s: .1 });
      for (let y = 0; y < 32; y++) for (let x = 0; x < 32; x++) {
        const X = x * u + 8 - 256, Y = y * u + 8 - 256, d = Math.hypot(X, Y); if (d > 249 || d < 160) continue;
        const col = big ? spectrum(Math.round(Math.atan2(Y, X) / D2R / 15) * 15 + 200) : m, lit = (-X - Y) / 340, edge = d > 233 || d < 176, k = Math.floor((d - 160) / 15), turn = Math.round(Math.atan2(Y, X) / D2R / 9), dark = k > 0 && k < 5 && turn % 5 === 0;
        // A bright row outside, a deep one inside, and dark notches between.
        let c = k >= 5 ? lite(col, .38) : k <= 0 ? dim(col, .45) : lit > .3 ? lite(col, .16) : lit < -.36 ? dim(col, .16) : col; if (dark) c = mix(col, '#080a18', .66);
        P.put(g => g.rect(x * u + .8, y * u + .8, u - 1.6, u - 1.6), { c, h: (dark ? .42 : .72) + r() * .1, s: .5 });
      }
      if (!big) for (const [cx, cy] of [[256, 52], [460, 256], [256, 460], [52, 256]]) { const q = 8; P.put(g => { g.rect(cx - 48, cy - 40, 96, 80); g.rect(cx - 40, cy - 48, 80, 96); }, { c: '#080a18', h: .35, s: .3 }); LOOT[v].forEach((row, j) => [...row].forEach((ch, i) => { const X = cx + (i - 4.5) * q, Y = cy + (j - 4.5) * q; const c = { '#': '#05060f', m, l: lite(m, .45), d: dim(m, .32), w: '#ffffff' }[ch]; if (c) P.put(g => g.rect(X, Y, q + .4, q + .4), { c, h: ch === '#' ? .7 : .95, s: .3 }); })); }
      // The screen.
      const sc = g => { const n = 20; for (let y = -n; y < n; y++) for (let x = -n; x < n; x++) if (Math.hypot(x + .5, y + .5) < 20.2) g.rect(256 + x * 8, 256 + y * 8, 8.4, 8.4); };
      P.put(sc, { c: '#05060f', h: .3 });
      P.clip(sc, () => { P.put(circle(152), { c: radial(256, 236, 10, 160, [[0, big ? '#26224e' : mix(m, '#080a18', .72)], [1, '#070915']]), h: .28, s: .7 }); for (let y = 100; y < 416; y += 8) P.put(g => g.rect(90, y, 340, 3), { c: '#000', a: .3 }); });
      const g = P.G; for (let y = 0; y < 32; y++) for (let x = 0; x < 32; x++) { const X = x * u + 8 - 256, Y = y * u + 8 - 256, d = Math.hypot(X, Y); if (d < 249 && d > 160 && (x * 7 + y * 13) % 11 === 0) { g.fillStyle = big ? 'rgba(255,255,255,.7)' : rgba(lite(m, .5), .75); g.fillRect(x * u, y * u, u, u); } }
    },
    side(P, v) {
      const big = v === 5, m = big ? '#ffffff' : VC[v]; P.put(g => g.rect(0, 0, 1440, 64), { c: '#05060f', h: .1 });
      for (let y = 0; y < 4; y++) for (let x = 0; x < 90; x++) { const col = big ? spectrum(Math.round(x * 4 / 15) * 15 + 200) : m, dark = ((x >> 1) + (y >> 1)) & 1; P.put(g => g.rect(x * 16 + .8, y * 16 + .8, 14.4, 14.4), { c: dark ? mix(col, '#080a18', .5) : y ? col : lite(col, .3), h: dark ? .5 : .85, s: .4 }); }
    },
  },

  // ---------------- Two neon tubes round the last of the sun. The special coin is a wheel.
  night_drive: {
    face(P, v) {
      const big = v === 5, m = VC[v]; if (big) return this.wheel(P);
      P.put(circle(254), { c: '#0b0618', h: .3, s: .9 }); P.put(circle(249), { c: '#4b3a78', h: .5, m: .8, s: 1 }); P.put(circle(243), { c: radial(256, 256, 170, 243, [[0, '#0d0720'], [.5, '#1c1038'], [1, '#0d0720']]), h: .3, s: .7 });
      // Brackets hold the tubes.
      for (const [k, w] of [[222, 15], [190, 11]]) { P.put(circle(k), { c: dim(m, .5), h: .55, line: w + 5 }); P.put(circle(k), { c: m, h: .85, line: w, s: 1 }); }
      for (const a of [45, 135, 225, 315]) { P.put(wedge(a, 7, 176, 241), { c: '#0b0618', h: .5 }); P.put(wedge(a, 5.200, 178, 239), { c: '#9d92c8', h: .95, m: 1, s: 1 }); P.at(a, 208, () => P.put(circle(5, 0, 0), { c: '#1b1230', h: .6 })); }
      P.put(circle(172), { c: '#9d92c8', h: .8, m: 1, s: 1 }); P.put(circle(164), { c: '#0b0618', h: .3 });
    },
    // The view: painted light, so nothing shades it.
    over(g, v, IMG, G) {
      const m = VC[v]; if (v === 5) return this.lamps(g, G);
      g.lineCap = 'butt'; for (const [k, w] of [[222, 5], [190, 4]]) for (const q of [g, G]) for (let i = 0; i < 4; i++) { q.beginPath(); q.arc(256, 256, k, (i * 90 - 37) * D2R, (i * 90 + 37) * D2R); for (const [ww, c] of q === g ? [[w * 5, rgba(m, .28)], [w, lite(m, .82)]] : [[w * 6, rgba(m, .4)], [w * 1.6, rgba(lite(m, .8), .8)]]) { q.strokeStyle = c; q.lineWidth = ww; q.stroke(); } }
      g.save(); g.beginPath(); circle(161)(g); g.clip();
      g.fillStyle = linear(0, 90, 0, 300, [[0, '#12062e'], [.55, '#4a1160'], [1, '#c22a7c']])(g); g.fillRect(80, 80, 360, 230);
      const r = seeded(12); for (let i = 0; i < 34; i++) { g.fillStyle = `rgba(255,255,255,${.3 + r() * .6})`; g.fillRect(100 + r() * 312, 96 + r() * 80, 2.4, 2.4); }
      g.fillStyle = 'rgba(255,120,140,.25)'; g.beginPath(); circle(108, 256, 214)(g); g.fill();
      g.save(); g.beginPath(); for (let y = 110; y < 300; y += 1) { const k = (y - 196) / 22, gap = y > 196 && (k % 1) < .12 + k * .09; if (!gap) g.rect(80, y, 360, 1.3); } g.clip(); g.fillStyle = linear(0, 122, 0, 300, [[0, '#ffe36a'], [.5, '#ff8a4c'], [1, '#ff2f8e']])(g); g.beginPath(); circle(90, 256, 212)(g); g.fill(); g.restore();
      // Hills, then the road.
      g.fillStyle = '#1d0a3a'; g.beginPath(); poly([[80, 292], [118, 254], [142, 276], [172, 240], [206, 282], [256, 290], [300, 284], [332, 246], [362, 274], [392, 250], [440, 296], [440, 310], [80, 310]])(g); g.fill();
      g.fillStyle = linear(0, 290, 0, 420, [[0, '#2a0b4a'], [1, '#0c0520']])(g); g.fillRect(80, 292, 360, 140); g.strokeStyle = m; g.globalAlpha = .75; g.lineWidth = 2.4;
      for (let i = -6; i <= 6; i++) { g.beginPath(); g.moveTo(256 + i * 24, 292); g.lineTo(256 + i * 90, 424); g.stroke(); } for (const y of [292, 303, 319, 342, 374, 414]) { g.beginPath(); g.moveTo(80, y); g.lineTo(440, y); g.stroke(); }
      g.globalAlpha = 1; g.fillStyle = radial(256, 258, 20, 118, [[0, 'rgba(12,5,32,.62)'], [.6, 'rgba(12,5,32,.4)'], [1, 'rgba(12,5,32,0)']])(g); g.fillRect(80, 80, 360, 360); g.restore();
    },
    wheel(P) {
      P.put(circle(254), { c: '#0c0c12', h: .45, s: .4 });
      // Tread, wall, then the chrome.
      for (let i = 0; i < 48; i++) P.put(wedge(i * 7.5, 2.7, 232, 254), { c: '#23232d', h: .75, s: .5 });
      P.put(circle(233), { c: '#181820', h: .8, s: .5 }); P.put(circle(222), { c: '#ff4fb0', h: .85, line: 4.500, s: .5 }); P.put(circle(204), { c: '#14141b', h: .7, s: .5 });
      P.put(circle(196), { c: '#d9def2', h: .95, m: 1, s: 1 }); P.put(circle(183), { c: '#07060f', h: .15 });
      P.put(circle(150), { c: '#3a3d52', h: .25, m: .8, line: 40 }); for (let i = 0; i < 28; i++) P.at(i * 360 / 28, 150, () => P.put(circle(3.400, 0, (i % 2 - .5) * 20), { c: '#07060f', h: .1 }));
      P.put(wedge(-28, 17, 124, 180), { c: '#ff2f8e', h: .5, s: 1 });
      for (let i = 0; i < 5; i++) P.at(i * 72 - 90, 0, () => { for (const s of [1, -1]) { const sp = q => g => { g.moveTo(s * 10 - 9 * q, -84); g.lineTo(s * 10 + 9 * q, -84); g.lineTo(s * 31 + 8 * q, -186); g.lineTo(s * 31 - 8 * q, -186); g.closePath(); }; P.put(sp(1.35), { c: '#07060f', h: .4 }); P.put(sp(1), { c: '#dfe4f7', h: .95, m: 1, s: 1 }); } });
      P.put(circle(112), { c: '#07060f', h: .4 }); P.put(circle(107), { c: '#dfe4f7', h: 1, m: 1, s: 1 }); P.put(circle(97), { c: radial(256, 226, 10, 100, [[0, '#241542'], [1, '#0b0618']]), h: .7, s: .6 });
    },
    lamps(g, G) { for (const q of [g, G]) { q.strokeStyle = 'rgba(255,79,176,.5)'; q.lineWidth = 12; q.beginPath(); circle(222)(q); q.stroke(); q.strokeStyle = '#ffd3ec'; q.lineWidth = 2.4; q.beginPath(); circle(222)(q); q.stroke(); } },
    side(P, v) {
      const big = v === 5, m = big ? '#1a1a22' : VC[v]; P.put(g => g.rect(0, 0, 1440, 64), { c: '#120926', h: .2, s: .6 });
      if (big) { for (let x = 0; x < 1440; x += 30) for (const s of [0, 1]) P.put(poly(s ? [[x + 12, 35], [x + 32, 35], [x + 22, 63], [x + 2, 63]] : [[x + 2, 1], [x + 22, 1], [x + 32, 29], [x + 12, 29]]), { c: '#2c2c38', h: .85, s: .5 }); P.put(g => g.rect(0, 30, 1440, 4), { c: '#ff4fb0', h: .3 }); return; }
      for (const [y, w] of [[18, 19], [46, 19]]) { P.put(g => g.rect(0, y - w / 2 - 2, 1440, w + 4), { c: dim(m, .5), h: .4 }); P.put(g => g.rect(0, y - w / 2, 1440, w), { c: linear(0, y - w / 2, 0, y + w / 2, [[0, m], [.4, lite(m, .75)], [.6, lite(m, .5)], [1, m]]), h: .8, s: .8 }); }
      for (const a of [45, 135, 225, 315]) P.put(g => g.rect(a * 4 - 20, 0, 40, 64), { c: '#9d92c8', h: .95, m: .9, s: 1 });
    },
  },

  // ---------------- Polished stone veined with gold, set with diamonds.
  high_roller: {
    gem(P, x, y, R, turn = 0) {
      const o = (a, k) => [x + Math.cos((a + turn) * D2R) * R * k, y + Math.sin((a + turn) * D2R) * R * k], tones = ['#ffffff', '#cfe6ff', '#86aee0', '#eef7ff', '#5f86c4', '#bcd8fb', '#ffffff', '#9cc0ee'];
      P.put(circle(R * 1.24, x, y), { c: '#4a2f0a', h: .5 }); P.put(circle(R * 1.14, x, y), { c: GOLD, h: .92, m: 1, s: 1 });
      P.put(circle(R, x, y), { c: '#a9c8ef', h: .8, s: 1 });
      for (let i = 0; i < 8; i++) { const a = i * 45; P.put(poly([o(a, 1), o(a + 22.5, 1), o(a + 22.5, .78)]), { c: tones[(i * 3 + 1) % 8], h: .8, s: 1 }); P.put(poly([o(a + 22.5, 1), o(a + 45, 1), o(a + 22.5, .78)]), { c: tones[(i * 5 + 2) % 8], h: .8, s: 1 }); P.put(poly([o(a, 1), o(a + 22.5, .78), o(a, .56), o(a - 22.5, .78)]), { c: tones[(i * 3) % 8], h: .86, s: 1 }); P.put(poly([o(a, .56), o(a + 22.5, .78), o(a + 45, .56)]), { c: tones[(i * 5 + 4) % 8], h: .9, s: 1 }); }
      P.put(poly([0, 45, 90, 135, 180, 225, 270, 315].map(a => o(a, .56))), { c: linear(x - R * .5, y - R * .5, x + R * .5, y + R * .5, [[0, '#ffffff'], [.5, '#d5e9ff'], [1, '#a7c9f3']]), h: .96, s: 1 });
    },
    face(P, v) {
      const big = v === 5, m = big ? '#1b1a22' : VC[v], r = seeded(200 + v * 3);
      P.put(circle(254), { c: '#6d4710', h: .3, m: .8 }); P.put(circle(251), { c: GOLD, h: .9, m: 1, s: 1 }); P.put(circle(239), { c: '#4a2f0a', h: .3 });
      P.put(circle(236), { c: radial(200, 160, 40, 330, [[0, lite(m, big ? .16 : .24)], [.5, m], [1, dim(m, .34)]]), h: .6, s: 1 });
      // Clouds in the stone, then the gold that fills its cracks.
      P.clip(band(176, 236), () => {
        for (let i = 0; i < 60; i++) { const [x, y] = pol(r() * 360, 176 + r() * 60), q = 14 + r() * 30; P.put(g => g.ellipse(x, y, q, q * .35, r() * 3, 0, TAU), { c: r() < .5 ? lite(m, .5) : dim(m, .5), a: .2, s: 1 }); }
        for (let i = 0; i < 13; i++) { let a = i * 360 / 13 + r() * 12, d = 172; const pts = [pol(a, d)]; while (d < 240) { a += (r() - .35) * 11; d += 7 + r() * 11; pts.push(pol(a, d)); } const tr = g => pts.forEach((p, j) => g[j ? 'lineTo' : 'moveTo'](...p)); P.put(tr, { c: '#5a3a08', h: .52, line: 4.4 }); P.put(tr, { c: '#ffd772', h: .66, line: 2.6, m: .8, s: 1 }); }
      });
      if (big) for (let i = 0; i < 24; i++) { const [x, y] = pol(i * 15, 206); this.gem(P, x, y, 17, i * 20); }
      else for (const a of SIX) { const [x, y] = pol(a, 206); this.gem(P, x, y, 22, a); }
      P.put(circle(177), { c: '#4a2f0a', h: .35 }); P.put(circle(174), { c: GOLD, h: .95, m: 1, s: 1 }); for (let i = 0; i < 90; i++) P.at(i * 4, 169, () => P.put(g => g.rect(-1.3, -4, 2.6, 8), { c: '#8a5f14', h: .6, m: .8 })); P.put(circle(162), { c: '#4a2f0a', h: .4 });
      if (big) {
        // One great diamond fills the middle.
        const tones = ['#f7fbff', '#b9d6fb', '#7fa9e2', '#dcecff', '#5b83c6', '#a5c8f5'], o = (a, k) => pol(a, 160 * k);
        P.put(circle(159), { c: '#9cc0ee', h: .5, s: 1 }); for (let i = 0; i < 16; i++) { const a = i * 22.5; P.put(poly([o(a, 1), o(a + 11.250, .8), o(a + 22.5, 1), o(a + 11.250, 1.02)]), { c: tones[(i * 5 + 1) % 6], h: .5, s: 1 }); P.put(poly([o(a, 1), o(a + 11.25, .8), o(a, .66), o(a - 11.25, .8)]), { c: tones[(i * 7 + 3) % 6], h: .6, s: 1 }); P.put(poly([o(a, .66), o(a + 11.25, .8), o(a + 22.5, .66)]), { c: tones[(i * 5 + 4) % 6], h: .7, s: 1 }); }
        P.put(poly(Array.from({ length: 16 }, (_, i) => o(i * 22.5, .66))), { c: linear(170, 160, 340, 350, [[0, '#ffffff'], [.5, '#e6f2ff'], [1, '#c3dcfa']]), h: .8, s: 1 });
      } else {
        P.put(circle(159), { c: radial(210, 190, 20, 250, [[0, '#fffdf6'], [.6, '#f6ecd6'], [1, '#d8c6a0']]), h: .5, s: .6 });
        // Engine-turned lines, fading before the number.
        for (let i = 0; i < 36; i++) P.within(g => { g.translate(256, 256); g.rotate(i * 10 * D2R); }, () => P.put(g => g.ellipse(0, 116, 13, 38, 0, 0, TAU), { c: '#c9a24e', h: .47, line: 1.7, a: .5, s: .8 }));
        P.put(circle(104), { c: radial(230, 226, 10, 130, [[0, '#fffdf6'], [1, '#f3e7cc']]), h: .52, s: .5 }); P.put(circle(104), { c: GOLD, h: .7, line: 4, m: 1, s: 1 });
      }
      const g = P.G; g.fillStyle = '#ffffff'; const spots = big ? [15, 105, 195, 285, 60, 240] : SIX; spots.forEach((a, i) => { const [x, y] = pol(a, 206); g.globalAlpha = .9; g.beginPath(); star4(x - 5, y - 6, i % 2 ? 30 : 40)(g); g.fill(); g.fillStyle = radial(x - 5, y - 6, 0, 20, [[0, 'rgba(255,255,255,.8)'], [1, 'rgba(255,255,255,0)']])(g); g.beginPath(); circle(20, x - 5, y - 6)(g); g.fill(); g.fillStyle = '#ffffff'; });
    },
    side(P, v) {
      const big = v === 5, m = big ? '#1b1a22' : VC[v], r = seeded(9 + v); P.put(g => g.rect(0, 0, 1440, 64), { c: linear(0, 0, 0, 64, [[0, lite(m, .2)], [1, dim(m, .2)]]), h: .5, s: 1 });
      for (let i = 0; i < 26; i++) { let x = r() * 1440, y = 0; const p = [[x, y]]; while (y < 64) { x += (r() - .5) * 34; y += 10 + r() * 12; p.push([x, y]); } P.put(g => p.forEach((q, j) => g[j ? 'lineTo' : 'moveTo'](...q)), { c: '#ffd772', h: .6, line: 3, m: .8 }); }
      for (const a of SIX) this.gem(P, a * 4, 32, 15, a); for (const y of [0, 55]) P.put(g => g.rect(0, y, 1440, 9), { c: GOLD, h: .95, m: 1, s: 1 });
    },
  },
});

// Buddy Court where it is drawn small: the sash fills half the chip, so the
// number is as large as on the other sets, and the buddy looks over it.
NEW.buddy_court.small = {
  ...NEW.buddy_court,
  over(g, v, IMG) { const n = this.who[v], im = IMG[n], [w, top, dx] = this.fit[n], k = w * 1.04 / im.width; g.save(); g.beginPath(); g.rect(60, 0, 392, 250); g.clip(); g.drawImage(im, 256 - w * .52 + (dx || 0), top - (n === 'walrus' ? 24 : n === 'hare1' ? 46 : 34), w * 1.04, im.height * k); g.restore(); },
  sash(P, v) { const big = v === 5, m = big ? '#1a1626' : VC[v], s = d => g => { g.moveTo(70 - d, 214 - d); g.quadraticCurveTo(256, 226 - d, 442 + d, 214 - d); g.lineTo(442 + d, 500); g.lineTo(70 - d, 500); g.closePath(); }; P.clip(circle(176), () => { P.put(s(9), { c: GOLD, h: .95, m: 1, s: 1 }); P.put(s(0), { c: big ? '#14101e' : mix(m, '#120f28', .82), h: .6, s: .3 }); }); P.put(circle(172), { c: GOLD, h: .95, m: 1, s: 1, line: 8 }); },
};

// ---------------- Tactical: machined, matte and quiet. The big one is black and red.
const DULLS = ['#9dc48d', '#82aed6', '#d6ad6c', '#d68a9f', '#a797d0', '#e0404f'];
const oct = (k, x = 256, y = 256) => poly(Array.from({ length: 8 }, (_, i) => [x + Math.cos((i * 45 + 22.5) * D2R) * k, y + Math.sin((i * 45 + 22.5) * D2R) * k]));
NEW.tactical = {
  face(P, v) {
    const m = DULLS[v];
    P.put(circle(254), { c: '#0d0e10', h: .25, s: .2 });
    // A knurled grip, then a stepped body.
    for (let i = 0; i < 96; i++) P.put(wedge(i * 3.75, 1.15, 236, 253), { c: '#33363c', h: .7, s: .35 });
    P.put(circle(238), { c: '#0b0c0e', h: .35 }); P.put(circle(234), { c: '#26282d', h: .72, s: .25 }); grain(P, 7, 900, 170, 233, '#4a4d55', .75, .35, 2.2); grain(P, 8, 700, 170, 233, '#0a0b0c', .66, .5, 2.2);
    for (const a of SIX) {
      // Chevrons cut into the body and filled with dull paint.
      for (const k of [222, 195]) { const c = w => g => { g.moveTo(...pol(a - 9.500, k)); g.lineTo(...pol(a, k - 17)); g.lineTo(...pol(a + 9.500, k)); }; P.put(c(), { c: '#08090a', h: .38, line: 18 }); P.put(c(), { c: m, h: .5, line: 10, s: .12 }); const g = P.G; g.strokeStyle = rgba(m, k === 195 ? .75 : .4); g.lineWidth = 9; g.beginPath(); c()(g); g.stroke(); }
      // Sunk screws between them.
      const [x, y] = pol(a + 30, 208); P.put(circle(16, x, y), { c: '#08090a', h: .3 }); P.put(circle(12.500, x, y), { c: '#5a5e67', h: .6, m: .7, s: .5 }); P.put(poly([0, 60, 120, 180, 240, 300].map(t => [x + Math.cos((t + a) * D2R) * 6.500, y + Math.sin((t + a) * D2R) * 6.500])), { c: '#0a0b0c', h: .2 });
    }
    P.put(oct(178), { c: '#08090a', h: .3 }); P.put(oct(172), { c: '#3a3d44', h: .85, s: .4 }); P.put(oct(161), { c: '#08090a', h: .35 }); P.put(oct(157), { c: m, h: .5, line: 6, s: .12 });
    // Carbon weave, too dark to fight the number.
    P.clip(oct(151), () => { P.put(circle(170), { c: '#0c0d0f', h: .3 }); for (let y = 0; y < 22; y++) for (let x = 0; x < 22; x++) { const on = (x + y) % 2; P.put(g => g.rect(92 + x * 15, 92 + y * 15, 14, 14), { c: on ? '#191b1f' : '#111215', h: on ? linear(0, 92 + y * 15, 0, 106 + y * 15, [[0, .3], [.5, .4], [1, .3]]) : linear(92 + x * 15, 0, 106 + x * 15, 0, [[0, .3], [.5, .4], [1, .3]]), s: .35 }); } });
  },
  side(P, v) {
    const m = DULLS[v]; P.put(g => g.rect(0, 0, 1440, 64), { c: '#0d0e10', h: .25 });
    for (let x = 0; x < 1440; x += 15) P.put(g => g.rect(x + 1.500, 5, 11, 54), { c: '#2c2f34', h: .7, s: .3 });
    for (const a of SIX) { const x = a * 4, w = v === 5 ? 30 : 46, tr = q => poly([[x - w - 14 - q, 0], [x + w - 14 + q, 0], [x + w + 14 + q, 64], [x - w + 14 - q, 64]]); P.put(tr(6), { c: '#08090a', h: .3 }); P.put(tr(0), { c: m, h: .6, s: .15 }); }
  },
};
