// Name tag frames in blocks. Every frame is painted on a grid of `p`-pixel blocks round a name; W x H blocks, H = 15.
// b(x, y, w, h, colour, alpha): blocks. The name sits in rows 4 to 10.
const FR = (() => {
  const L = { cyan: '#7ff0ff', coral: '#ff8a7a', mint: '#5ef2c2', amber: '#ffb36b', violet: '#b49cff', pink: '#ff6fb5', warm: '#fff3e0', gold: '#ffd166', fire: '#ff7a4d', wood: '#e0925a', ice: '#a9e4ff', snow: '#f2f7ff', red: '#ff4b46', green: '#7dff6a' };
  const ring = (b, x, y, w, h, c, a = 1) => { b(x, y, w, 1, c, a); b(x, y + h - 1, w, 1, c, a); b(x, y + 1, 1, h - 2, c, a); b(x + w - 1, y + 1, 1, h - 2, c, a); };
  const corners = (b, W, H, n, c, o = 0, t = 1) => { for (const [x, sx] of [[o, 1], [W - 1 - o, -1]]) for (const [y, sy] of [[o, 1], [H - 1 - o, -1]]) { b(sx > 0 ? x : x - n + 1, sy > 0 ? y : y - t + 1, n, t, c); b(sx > 0 ? x : x - t + 1, sy > 0 ? y : y - n + 1, t, n, c); } };
  const pix = (b, x, y, rows, ink) => rows.forEach((r, j) => [...r].forEach((l, i) => ink[l] && b(x + i, y + j, 1, 1, ink[l])));
  return {
    old: ['Neon name tag', 'The first frame there was. Still yours.', 5, 5, (b, W, H) => { ring(b, 0, 1, W, H - 2, L.violet); ring(b, 2, 3, W - 4, H - 6, L.mint); }],
    tactical: ['Tactical', 'Matte black plate, red corners. No talking.', 8, 8, (b, W, H) => {
      b(1, 1, W - 2, H - 2, '#0b0c10'); b(2, 2, W - 4, H - 4, '#15171d'); ring(b, 1, 1, W - 2, H - 2, '#3b3f49');
      corners(b, W, H, 4, L.red);
      pix(b, 3, 5, ['r.r..', '.r.r.', '..r.r', '.r.r.', 'r.r..'], { r: L.red });
      for (let i = 0; i < 3; i++) b(W - 5, 5 + i * 2, 2, 1, '#6d7382');
    }],
    nightops: ['Night Ops', 'Seen through the green goggles.', 7, 7, (b, W, H, t) => {
      b(1, 1, W - 2, H - 2, '#04140a'); for (let y = 2; y < H - 2; y += 2) b(1, y, W - 2, 1, L.green, .07);
      corners(b, W, H, 5, L.green); const m = Math.floor(W / 2); b(m, 0, 1, 2, L.green); b(m, H - 2, 1, 2, L.green); b(0, 7, 2, 1, L.green); b(W - 2, 7, 2, 1, L.green);
      if (t % 2 < 1.3) b(W - 5, 3, 2, 2, L.red); b(3, 11, 3, 1, L.green, .6);
    }],
    campfire: ['Campfire Nights', 'Logs all round and a fire that never goes out.', 5, 5, (b, W, H, t) => {
      b(1, 3, W - 2, H - 4, '#1c0f0c'); for (let x = 0; x < W; x++) { const n = Math.sin(x * 1.7 + t * 5) + Math.sin(x * .9 - t * 3.1), h = Math.max(0, Math.round(1.3 + n * .9)); if (x < 1 || x > W - 2) continue; for (let i = 0; i < h; i++) b(x, 2 - i, 1, 1, i === 0 ? L.gold : i === 1 ? L.amber : L.fire); }
      b(0, 3, W, 1, L.wood); b(0, H - 2, W, 2, '#8a4f2c'); b(0, H - 2, W, 1, L.wood); for (const x of [0, W - 2]) { b(x, 3, 2, H - 3, '#8a4f2c'); b(x + (x ? 1 : 0), 3, 1, H - 3, L.wood); b(x, 6, 2, 1, '#5e331c'); b(x, 10, 2, 1, '#5e331c'); }
      for (let x = 4; x < W - 3; x += 6) b(x, H - 1, 2, 1, '#5e331c');
    }],
    eightbit: ['8-Bit', 'Insert coin. Player one is ready.', 9, 5, (b, W, H, t) => {
      b(0, 0, W, H, '#000'); ring(b, 0, 0, W, H, '#39ff88'); for (let x = 2; x < W - 2; x += 2) { const k = Math.floor(x / 2 + t * 4) % 3 ? '#e07bff' : '#7a3a94'; b(x, 2, 1, 1, k); b(x, H - 3, 1, 1, k); }
      pix(b, 3, 5, ['.gg.', 'gwgg', 'gwgg', 'gwgg', '.gg.'], { g: L.gold, w: L.warm });
    }],
    nightdrive: ['Night Drive', 'A sunset that keeps up with you.', 5, 12, (b, W, H) => {
      ['#1b0a3a', '#240c44', '#2e0e4d', '#3a1056', '#46125c', '#521460'].forEach((c, i) => b(1, 1 + i * 2, W - 2, 2, c)); b(1, 12, W - 2, 2, '#160726');
      pix(b, W - 11, 2, ['..aaaa..', '.aaaaaa.', 'aaaaaaaa', 'aaaaaaaa', 'cccccccc', '........', 'pppppppp', '........', 'pppppppp'], { a: L.gold, c: L.coral, p: L.pink });
      b(1, 11, W - 2, 1, L.cyan); for (let x = 3; x < W - 1; x += 4) b(x, 12, 1, 2, L.cyan, .55); ring(b, 0, 0, W, H, L.pink);
    }],
    dragon: ['Dragon Keep', 'Castle stone, with one eye open.', 11, 5, (b, W, H, t) => {
      b(0, 2, W, H - 2, '#3b3d4d'); for (let x = 0; x < W; x += 4) b(x, 0, 2, 2, '#8e93a8'); b(0, 2, W, 1, '#8e93a8'); for (let y = 3; y < H; y += 3) b(0, y + 2, W, 1, '#2a2b39'); for (let y = 3, i = 0; y < H; y += 3, i++) for (let x = i % 2 ? 3 : 6; x < W; x += 7) b(x, y, 1, 2, '#2a2b39');
      b(9, 4, W - 12, 8, '#0d0e18'); ring(b, 9, 4, W - 12, 8, L.gold, .9);
      const open = t % 5 > .25; pix(b, 1, 5, open ? ['.mmmmm.', 'mmgmgmm', 'mgglggm', 'mmglgmm', '.mmmmm.'] : ['.......', 'mmmmmmm', 'mmmmmmm', '.......', '.......'], { m: '#2bb39a', g: L.gold, l: '#0a1030' });
    }],
    roller: ['High Roller', 'Ivory, gold and four small diamonds.', 6, 6, (b, W, H, t) => {
      b(1, 1, W - 2, H - 2, '#12100a'); ring(b, 0, 0, W, H, L.gold); ring(b, 2, 2, W - 4, H - 4, '#a87f2c'); for (const x of [0, W - 5]) for (const y of [0, H - 5]) pix(b, x, y, ['..d..', '.dwd.', 'dwddd', '.ddd.', '..d..'], { d: L.ice, w: '#fff' });
      const s = Math.floor(t * 14) % (W * 2); if (s < W - 1) b(s, 0, 2, 1, '#fff');
    }],
    court: ['Buddy Court', 'A crown and a gold rope. Bowing is optional.', 5, 5, (b, W, H) => {
      b(1, 3, W - 2, H - 4, '#1f1748'); ring(b, 0, 2, W, H - 2, L.violet); for (let x = 1; x < W - 1; x++) b(x, x % 2 ? 3 : 4, 1, 1, L.gold), b(x, H - (x % 2 ? 2 : 3), 1, 1, L.gold);
      pix(b, Math.floor(W / 2) - 4, 0, ['g...g...g', 'gg.ggg.gg', 'ggggggggg', 'gpgcgpgcg', 'ggggggggg'].slice(0, 4), { g: L.gold, p: L.pink, c: L.cyan });
    }],
    kraken: ['Under the Kraken', 'It is only holding on. Probably.', 8, 8, (b, W, H, t) => {
      b(1, 1, W - 2, H - 2, '#06303a'); b(1, 9, W - 2, 5, '#04222c'); ring(b, 0, 0, W, H, '#2fd6c0'); const s = Math.floor(t * 2) % 2;
      const arm = ['..ppp..', '.pp.pp.', '.p...p.', '.p..pp.', '.pp....', '..pp...', '...pp..', '...ppp.', '..pppp.', '.ppppp.', 'pppppp.', 'pppppp.'];
      pix(b, 0, 3 - s, arm.concat(s ? ['pppppp.'] : []), { p: L.pink }); pix(b, W - 7, 2 + s, arm.concat(s ? [] : ['pppppp.']).map(r => [...r].reverse().join('')), { p: L.pink });
      for (const [x, y] of [[2, 11], [3, 13], [W - 4, 11], [W - 5, 13]]) b(x, y, 1, 1, '#ffd0ea'); b(Math.floor(W * .4), 12 - Math.floor(t * 2) % 4, 1, 1, L.cyan, .7);
    }],
    aurora: ['Aurora', 'Northern light that will not sit still.', 5, 5, (b, W, H, t) => {
      b(1, 2, W - 2, H - 3, '#0a1238'); const at = x => { const k = (Math.sin(x / W * 5 + t * .9) + 1) / 2; return k < .5 ? [L.mint, L.cyan][k * 4 | 0] : [L.cyan, L.violet][(k - .5) * 4 | 0]; };
      for (let x = 0; x < W; x++) { const h = 1 + Math.round(1 + Math.sin(x * .45 + t * 1.6) + .6 * Math.sin(x * .21 - t)), c = at(x); b(x, 2, 1, 1, c); for (let i = 1; i <= h; i++) b(x, 2 + i, 1, 1, c, .5 / i); if (h > 2) b(x, 1, 1, 1, c, .8); if (h > 3 || h > 2 && x % 3 === 0) b(x, 0, 1, 1, c, .5); b(x, H - 1, 1, 1, at(W - x)); }
      b(0, 2, 1, H - 2, at(0)); b(W - 1, 2, 1, H - 2, at(W));
    }],
    ice: ['Ice Blocks', 'Cut from the lake, still dripping.', 5, 5, (b, W, H) => {
      b(0, 0, W, 12, '#5aa9dc'); b(3, 3, W - 6, 6, '#0b1a44'); for (let x = 0, i = 0; x < W; x += 5, i++) { b(x, 0, 4, 2, i % 3 ? L.ice : L.snow); b(x + 2, 10, 4, 2, i % 3 === 1 ? L.snow : L.ice); } b(0, 0, W, 1, L.snow); for (const x of [0, W - 2]) for (const y of [3, 6]) b(x, y, 2, 2, y === 3 ? L.ice : L.snow); b(W - 0, 0, 0, 0, L.ice);
      b(0, 12, W, 0, L.ice); [3, 2, 1, 3, 1, 2, 3, 1].forEach((h, i) => { const x = 2 + Math.round(i * (W - 5) / 7); b(x, 12, 1, h, L.cyan); if (h > 1) b(x + 1, 12, 1, h - 1, L.ice); });
    }],
    snowcap: ['Snow Block', 'A square of the village, snow and all.', 5, 5, (b, W, H) => {
      b(0, 0, W, H, '#7a4a2e'); for (let i = 0; i < W * 1.5; i++) b((i * 17) % W, 4 + (i * 7) % 11, 1, 1, i % 3 ? '#93603c' : '#5b341f'); b(2, 4, W - 4, 8, '#130d14'); b(0, 0, W, 2, L.snow); for (let x = 0; x < W; x++) { const h = [1, 2, 2, 1, 3, 1, 1, 2, 1, 3, 2, 1][x % 12]; b(x, 2, 1, h, h > 2 ? '#cfe2ff' : L.snow); } b(2, 4, W - 4, 1, '#130d14', .35);
    }],
  };
})();
/** The canvas of a frame round `words`, blocks of `p` px, text `size` px. `t`: seconds. */
function framePic(id, words, { p = 3, size = p * 6, t = 1.6, x = 2 } = {}) {
  const [, , left, right, draw] = FR[id] ?? FR.tactical, c = document.createElement('canvas'), g = c.getContext('2d'), font = `700 ${size}px "DM Sans",sans-serif`;
  g.font = font; const tw = g.measureText(words).width, W = Math.ceil((tw + p * 2) / p) + left + right, H = 15, m = 7;
  c.width = (W * p + m * 2) * x; c.height = (H * p + m * 2) * x; c.style.width = `${W * p + m * 2}px`; c.style.height = `${H * p + m * 2}px`; g.scale(x, x); g.translate(m, m);
  const b = (X, Y, w, h, color, a = 1) => { g.globalAlpha = a; g.fillStyle = color; g.fillRect(X * p, Y * p, w * p, h * p); g.globalAlpha = 1; };
  draw(b, W, H, t); g.font = font; g.textBaseline = 'middle'; g.fillStyle = '#fff8ee'; g.shadowColor = '#000'; g.shadowBlur = 3 * x; g.fillText(words, (left + (W - left - right - tw / p) / 2) * p, ((MID[id] ?? 7.6) + .15) * p); return c;
}
const MID = { campfire: 8.4, nightdrive: 6.6, dragon: 8.1, court: 8.9, aurora: 8.8, ice: 6.1, snowcap: 8.4, tactical: 7.5, nightops: 7.5 };
