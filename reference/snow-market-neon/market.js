// Snow Market in block neon: three whole versions of one page. Names of friends and of Thomas's own things are made up.
WINDOWS.mid = [1280, 800]; for (const k of ['small', 'mid', 'laptop', 'tall', 'hd', 'wide']) { const v = WINDOWS[k]; delete WINDOWS[k]; WINDOWS[k] = v; }
view.version = new URLSearchParams(location.search).get('v') ?? '3';
SIGNS[0][2] = 'icon-home'; SIGNS[2][2] = 'icon-games';
const MOVES = !matchMedia('(prefers-reduced-motion: reduce)').matches, pic = p => ART[p.includes('/') ? p : `places/${p}`];
const coin = '<img src="' + pic('shell') + '" alt="" class="sh">';
/** Short, as the app writes it on the shelf: 1,200 and 1B. */
const big = m => { if (m < 1e6) return m.toLocaleString('en-US'); const i = Math.floor(Math.log10(m) / 3); return `${Math.floor(m / 10 ** (i * 3) * 10 + 1e-6) / 10}${['', 'K', 'M', 'B', 'T', 'Qa', 'Qi', 'Sx', 'Sp', 'Oc', 'No', 'De'][i] ?? ''}`; };
const cost = n => `${coin}<span class="amt">${big(n)}</span>`;
const cache = {}; const frameURL = (id, words, p, t = 1.6) => cache[`${id}|${words}|${p}|${t.toFixed(1)}`] ??= framePic(id, words, { p, t, x: 3 }).toDataURL();
document.fonts.ready.then(() => { for (const k in cache) delete cache[k]; });

// ---- What is sold. Words and prices are the app's own; only the name tag frames are new.
const T = (id, name, pic, price, about, extra = {}) => ({ id, name, pic, price, about, kind: 'item', at: 'ground', ...extra });
const CLOTHES = [
  T('scarf', 'Aurora scarf', 'aurora-scarf', 450, 'Knitted from a bit of northern light. Mint at one end, violet at the other.', { kind: 'wear' }),
  T('muffs', 'Earmuffs', 'earmuffs', 250, 'Warm ears, and an excuse for not having heard you.', { kind: 'wear' }),
  T('shades', 'Snow shades', 'snow-shades', 300, 'For bright snow, and for looking like nothing happened.', { kind: 'wear' }),
  T('tie', 'Bow tie', 'bow-tie', 200, 'For the blackjack table, or a very formal update.', { kind: 'wear' }),
];
const TAGS = Object.entries(FR).filter(([id]) => id !== 'old').map(([id, [name, about]]) => T(`t-${id}`, name, `frame:${id}`, 250, about, { kind: 'tag', frame: id }));
const YARD = [
  T('sled', 'Little sled', 'sled', 600, 'Leans against the igloo, ready for a hill nobody has found yet.'),
  T('snowman', 'Tiny snowman', 'snowman', 350, 'Smaller than your buddy, which is the point.'),
  T('lamps', 'Path lamps', 'path-lamps', 400, 'Two little lamps to find the door by.'),
  T('fishing', 'Fishing hole', 'fishing-hole', 900, 'A quiet spot by the igloo, with a rod and no hurry at all.'),
];
const LIGHTS = [
  T('lights', 'String lights', 'lights-string', 500, 'A row of little lamps over the igloo.', { at: 'dome' }),
  T('lanterns', 'Paper lanterns', 'lights-lanterns', 600, 'Fewer, bigger, warmer. Paper lanterns over the igloo.', { at: 'dome' }),
  T('aurora', 'Aurora lights', 'lights-aurora', 700, 'A string that borrowed its colours from the sky.', { at: 'dome' }),
  T('icicles', 'Icicle lights', 'lights-icicle', 550, 'Cold little drips of light along the roof.', { at: 'dome' }),
];
const STAR = T('star', 'Paper star', 'paper-star', 800, 'Folded from the brightest paper in the igloo. It goes on top. It insists.', { at: 'top', month: true });
const D = (id, name, pic, price, about, at = 'ground') => T(id, name, pic, price, about, { kind: 'decor', at });
const SPOT = [
  D('flag', 'Door flag', 'flag-mint', 250, 'A pennant in your buddy\'s own glow. It says somebody lives here.'),
  D('spruce', 'Little spruce', 'spruce', 300, 'Knee high and very serious about it.'),
  D('snowlantern', 'Snow lantern', 'snow-lantern', 350, 'A heap of snowballs with a light tucked inside.'),
  D('chimney', 'Stovepipe', 'stovepipe', 400, 'A curl of smoke, so friends know the kettle is on.', 'top'),
  D('vane', 'Fish vane', 'vane', 450, 'Points wherever the wind goes. The fish has opinions.', 'top'),
  D('stones', 'Stone stack', 'stone-stack', 300, 'Five stones, balanced. Nobody breathe.'),
  D('chair', 'Deck chair', 'deck-chair', 350, 'For watching the others work.'),
  D('rack', 'Fish rack', 'fish-rack', 400, 'Three fish out to dry. Counted daily.'),
  D('window', 'Ice window', 'ice-window', 300, 'A round window that glows when you are in.'),
  D('fort', 'Snow fort', 'snow-fort', 500, 'A low wall and a flag. Ready for anything.'),
];
const SKY = [
  D('moon', 'Crescent moon', 'moon', 500, 'Hung a little crooked, on purpose.', 'sky'),
  D('snowfall', 'Soft snowfall', 'snowfall', 600, 'A few slow flakes. Never enough to shovel.', 'sky'),
  D('balloon', 'Passing balloon', 'balloon', 900, 'Drifts over now and then. Nobody knows whose it is.', 'sky'),
  D('terns', 'Line of terns', 'tern', 450, 'Five of them, always going somewhere.', 'sky'),
  D('boardwalk', 'Boardwalk', 'boardwalk', 500, 'Planks from igloo to igloo. Dry feet for all.', 'path'),
  D('paws', 'Paw trail', 'paws', 350, 'Somebody walked through. Recently.', 'path'),
  D('bunting', 'Bunting', 'bunting', 700, 'Little flags strung from one igloo to the next.', 'path'),
];
const K = (id, name, price, about, kind = 'deck') => T(`${kind}-${id}`, name, `cut/${kind}-${id}`, price, about, { kind, big: `cut/${kind === 'deck' ? 'fan' : 'stack'}-${id}` });
const DECKS = [
  K('plain', 'Plain cards', 0, 'The ones everybody starts with.'), K('campfire', 'Campfire Nights', 1e9, 'Warm embers for late nights.'),
  K('bit', '8-Bit', 1e12, 'Pixel suits and pixel numbers on a black screen.'), K('kraken', 'Under the Kraken', 1e15, 'Deep water, glowing suits, and the Kraken on the back.'),
  K('drive', 'Night Drive', 1e18, 'Sunset stripes and a neon grid.'), K('dragon', 'Dragon Keep', 1e21, 'Carved stone, with the elder dragon guarding the back.'),
  K('roller', 'High Roller', 1e24, 'Ivory and gold.'), K('court', 'Buddy Court', 1e27, 'Your buddy is the Jack, Queen and King. Mr. Walrus takes the Ace.'),
  K('tactical', 'Tactical', 1e30, 'Matte black kit with chevrons.'),
];
const CHIPS = [
  K('plain', 'Plain chips', 0, 'The ones everybody starts with.', 'chip'), K('campfire', 'Campfire Nights', 1e9, 'Hot coals round a log. Every value burns in its own colour.', 'chip'),
  K('bit', '8-Bit', 1e12, 'Little blocks round an old screen, with loot on the rim.', 'chip'), K('drive', 'Night Drive', 1e18, 'Neon tubes round a sunset. The big one is the car\'s wheel.', 'chip'),
  K('dragon', 'Dragon Keep', 1e21, 'A dragon curled round every chip. The big one is its eye.', 'chip'), K('roller', 'High Roller', 1e24, 'Polished stone, gold and diamonds.', 'chip'),
  K('court', 'Buddy Court', 1e27, 'Gold rope and a buddy on every value. Mr. Walrus gets the big one.', 'chip'), K('tactical', 'Tactical', 1e30, 'Matte black, machined and quiet.', 'chip'),
];
const O = (id, name, pic, price, day, about, at) => T(id, name, pic, price, about, { kind: 'once', day, at });
const ONCE = [
  O('firework', 'Firework', 'firework', 40, 3, 'Bursts over the village for everyone inside right now.', 'burst'),
  O('skylantern', 'Sky lantern', 'sky-lantern', 60, 1, 'Floats up from your igloo and stays out until midnight.', 'sky'),
  O('sparkler', 'Sparkler', 'sparkler', 20, 3, 'Your buddy holds it for an hour and feels important.', 'held'),
  O('cocoa', 'Round of cocoa', 'cocoa', 80, 1, 'A warm mug by every friend\'s door for the evening, from you.', 'ground'),
];
const P_ = (id, name, pic, pot, put, names, about) => T(id, name, pic, 0, about, { kind: 'project', pot, put, names });
const G = (id, name, pic, about, done) => T(id, name, pic, 0, about, { kind: 'goal', done });
const TOGETHER = [
  G('harbour', 'The old harbour', 'harbour', 'The old harbour, with a boat in it again. It stands for everyone once it\'s raised.'),
  G('lighthouse', 'Isla\'s lighthouse', 'lighthouse', 'Isla\'s lighthouse, so nobody comes home in the dark.', true),
  P_('arch', 'Village gate', 'gate', 2000, 1240, ['Kim', 'Riley', 'Sam'], 'An arch at the end of the path, with the village\'s name on a board.'),
  P_('greatspruce', 'The great spruce', 'great-spruce', 4000, 380, ['Sam'], 'One big tree in the middle. Each friend hangs one bauble in their glow.'),
  P_('bell', 'Village bell', 'bell-frame', 3000, 0, [], 'Swings once when a friend comes inside.'),
  P_('bandstand', 'Bandstand', 'bandstand', 3500, 3420, ['Kim', 'Alexandria-Rose', 'Riley', 'Sam', 'Jo', 'Maximilian'], 'Lights up when somebody is playing music.'),
  P_('walrus', 'Snow Walrus', 'snow-walrus', 2500, 900, ['Jo'], 'Mr. Walrus, in snow. He says it looks nothing like him.'),
  P_('wish', 'Wishing hole', 'wishing-hole', 1500, 1500, ['Kim', 'Sam'], 'Toss in 5 shells a day and get a wish back.'),
];
const S = (id, name, pic, price, about, at = 'ground') => T(id, name, pic, price, about, { kind: 'stall', at });
const THOMAS = [S('s-drum', 'Frozen drum', 'stone-stack', 650, 'It only plays in B flat. Nobody minds.'), S('s-lamp', 'Harbour lamp', 'path-lamps', 1200, 'Pocket sized. Guides very small boats.'), S('s-kite', 'Night kite', 'kite', 900, 'Hangs over the igloo and hums.', 'sky')];
const LONG = S('s-long', 'The Extremely Long Sleigh Of Sams', 'sled', 46400000000, 'So long that it has to be parked in two goes, and the back half still says it was never told where the front half went. Ask Sam. Sam knows.');
// No longer sold. Only somebody who owns one still finds it, on the shelf where it fits.
const KEPT = { tag: T('k-tag', 'Neon name tag', 'frame:old', 250, 'The first frame there was. Still yours.', { kind: 'tag', kept: true, frame: 'old' }), backs: T('k-backs', 'Card backs', 'old/backs', 300, 'Aurora backs on the cards, in Igloo 21 and in Igloo Hold\'em.', { kind: 'use', kept: true }), ice: T('k-ice', 'Ice chips', 'old/ice', 350, 'The chips used at the Igloo Hold\'em table, cut from ice. They don\'t melt.', { kind: 'use', kept: true }) };

const FINISH = ['Plain', 'Frosted', 'Copper', 'Silver', 'Gold', 'Ember', 'Midnight', 'Aurora', 'Banadium'], TENS = [6, 14, 23, 32, 41, 50, 60, 70];
const PAINT = ['transparent', '#c2e0ff', '#d27442', '#a4a9b2', '#f4c24a', '#ff6a3c', '#4a55b0', 'linear-gradient(135deg,#5ef2c2,#b49cff)', 'linear-gradient(135deg,#fff3e0,#7ff0ff,#ff7fb8)'];
const RESTS = ['muffs', 'snowman', 'icicles', 'spruce', 'stones', 'fort', 'snowfall', 'paws', 't-kraken', 't-court', 't-ice'], BACK = ['scarf', 'sled', 'aurora', 'flag', 'chair', 'moon', 'boardwalk'];
const BY = {}; for (const l of [CLOTHES, TAGS, YARD, LIGHTS, [STAR], SPOT, SKY, DECKS, CHIPS, ONCE, TOGETHER, THOMAS, [LONG], Object.values(KEPT)]) for (const t of l) BY[t.id] = t;

/** The menu: [id, words, picture, groups], a group: [id, words, picture, things]. */
const menu = (s, close) => [
  ['new', 'New', 'paper-star', [...(close ? [['month', 'Just in', 'paper-star', [STAR, ...(s.long ? [LONG] : []), ...THOMAS]]] : [['month', 'New in December', 'paper-star', [STAR]], ['thomas', 'From Thomas', 'cocoa', s.long ? [LONG, ...THOMAS] : THOMAS]]), ['back', 'Back this week', 'sled', BACK.map(i => BY[i])]]],
  ['wear', 'Wear', 'aurora-scarf', [['clothes', 'Clothes', 'aurora-scarf', CLOTHES], ['tags', 'Name tags', 'frame:tactical', TAGS.concat(s.kept ? [KEPT.tag] : [])]]],
  ['corner', 'Buddy corner', 'icon-home', [['yard', 'By the igloo', 'sled', YARD.concat(s.owned.star ? [STAR] : [])], ['lights', 'Lights', 'lights-string', LIGHTS]]],
  ['games', 'Games', 'icon-games', [['cards', 'Cards', 'cut/deck-drive', DECKS.concat(s.kept ? [KEPT.backs] : [])], ['chips', 'Chips', 'cut/chip-plain', CHIPS.concat(s.kept ? [KEPT.ice] : [])]]],
  ['village', 'Village', 'gate', [['spot', 'Your spot', 'flag-mint', SPOT], ['sky', 'Sky and path', 'moon', SKY], ['once', 'Use once', 'firework', ONCE], ['together', 'Built together', 'bandstand', TOGETHER]]],
].map(([a, b, c, g]) => [a, b, c, g.filter(x => x[3].length)]);

const resting = (s, t) => RESTS.includes(t.id) && !s.owned[t.id];
const mine = (s, t) => t.price === 0 && (t.kind === 'deck' || t.kind === 'chip') || t.kept || !!s.owned[t.id];
const inUse = (s, t) => t.kind === 'deck' ? s.deck === t.id : t.kind === 'chip' ? s.chips === t.id : t.kind === 'tag' ? s.tag === t.id : !!s.out[t.id];
/** The small line under a thing. */
function under(s, t) {
  if (t.kind === 'once') return cost(t.price);
  if (t.kind === 'project') return t.put >= t.pot || s.built[t.id] ? '<b class="t-mint">Built</b>' : s.site ? `${big(t.put + (s.put[t.id] ?? 0))} / ${big(t.pot)}` : `Pot of ${big(t.pot)}`;
  if (t.kind === 'goal') return t.done ? '<b class="t-mint">Standing</b>' : s.site ? `${s.given} of 20` : 'Waiting';
  if (mine(s, t)) return inUse(s, t) ? `<b class="t-mint">${t.kind === 'wear' ? 'Wearing' : ['deck', 'chip', 'use', 'tag'].includes(t.kind) ? 'In use' : 'Out'}</b>` : '<i>Yours</i>';
  if (resting(s, t)) return '<i>Monday</i>';
  return `<span class="${s.shells < t.price ? 't-muted' : ''}">${cost(t.price)}</span>`;
}
/** Its picture on a shelf or in a slot. */
const face = (t, name = 'Biscuit') => `<img src="${t.frame ? frameURL(t.frame, name, 3) : pic(t.pic)}" alt="">`;
const small = p => `<img src="${p.startsWith('frame:') ? frameURL(p.slice(6), 'Ab', 3) : pic(p)}" alt="">`;

// ---- The stage: the same night, snow and hills as today, with things at the size they have on Home.
const NAT = n => { const z = SIZE[n]; const w = z[0] || (n.startsWith('cut/') ? 150 : 100); return { w, h: w * z[2] / z[1], fx: z[3] / z[1], fy: z[4] / z[2] }; };
/** One picture with its foot (or its hook) at x, y in the world, k: scale. */
const put_ = (n, x, y, k = 1, extra = '') => { const z = NAT(n); return { l: x - z.w * k * z.fx, t: y - z.h * k * z.fy, w: z.w * k, h: z.h * k, src: pic(n), extra }; };
const buddy = (x, y, h = 150, src = 'cut/fox-now') => { const z = SIZE[src], w = h * z[1] / z[2]; return { l: x - w / 2, t: y - h, w, h, src: pic(src), extra: '' }; };
function world(s, t, wide) {
  const house = (x, y = 0) => put_('igloo-awake', x, y), base = t.pic, z = SIZE[base] ? NAT(base) : { w: 100, h: 100 };
  const ghost = t.kind === 'project' && t.put + (s.put[t.id] ?? 0) < t.pot && !s.built[t.id] ? `opacity:${(.35 + .5 * (t.put + (s.put[t.id] ?? 0)) / t.pot).toFixed(2)}` : t.kind === 'goal' && !t.done ? 'opacity:.6' : '';
  if (t.at === 'dome') return [[house(0), put_(base, -6, t.id === 'icicles' ? -52 : -58, 1.62), buddy(212, 30, 150)], [62, -100, 470]];
  if (t.at === 'top') return [[house(0), put_(base, t.id === 'vane' ? 62 : t.id === 'chimney' ? -52 : 8, t.id === 'vane' || t.id === 'chimney' ? -128 : -146, t.id === 'star' ? 1.35 : 1.15), buddy(212, 30, 150)], [62, -128, 470]];
  if (t.at === 'sky') return [[house(-70), buddy(120, 34, 140), put_(base, t.id === 'snowfall' ? 20 : 130, { moon: -190, snowfall: -90, terns: -300, balloon: -345, skylantern: -330, 's-kite': -330 }[t.id] ?? -300, t.id === 'snowfall' ? 2.2 : t.id === 'terns' ? 1.5 : 1.15)], [22, -150, 500]];
  if (t.at === 'burst') return [[house(-70), buddy(120, 34, 140), put_(base, 110, -110, 1.7)], [22, -165, 540]];
  if (t.at === 'held') return [[house(-190), buddy(28, 26, 175), put_(base, 122, -30, 1.05)], [10, -90, 380]];
  if (t.at === 'path') return [[put_('little-violet', -205, -44), put_('little-amber', 215, -44), put_(base, 0, t.id === 'bunting' ? 8 : 16, t.id === 'bunting' ? 1.75 : 1.4), buddy(0, 92, 125)], [0, -34, 590]];
  if (t.kind === 'project' || t.kind === 'goal') return [[{ ...put_(base, 0, 0), extra: ghost }, buddy(z.w / 2 + 62, 26, 130)], [38, -z.h / 2 + 6, Math.max(400, z.h * 1.36, z.w + 230)]];
  const iw = 145, x = iw + z.w / 2 + 16; return [[house(0), put_(base, x, 26), buddy(x + z.w / 2 + 66, 34, 140)], [x - 10, -58, 390 + z.w * .4]];
}
const STARS = Array.from({ length: 46 }, (_, i) => [(i * 61.8) % 100, (i * 37.7) % 66, i % 5 ? 2 : 3, .35 + (i * 7 % 6) / 10]);
/** o.shift: how far right of the middle the thing stands, as a part of the width. */
function stage(s, t, w, h, o = {}) {
  const gy = h * (o.ground ?? .84); let body = '', k = 1;
  const img = (q, k, ox, oy) => `<i class="px" style="left:${(q.l * k + ox).toFixed(1)}px;top:${(q.t * k + oy).toFixed(1)}px;width:${(q.w * k).toFixed(1)}px;height:${(q.h * k).toFixed(1)}px;background-image:url(${q.src});${q.extra}"></i>`;
  const mid = w * (.5 + (o.shift ?? 0)), room = w * (o.part ?? 1);
  const lone = (src, wide, tall, y) => { const z = SIZE[src] ?? [0, 1, 1], f = Math.min(room * wide / z[1], h * tall / z[2]); return `<i class="px" style="left:${mid - z[1] * f / 2}px;top:${h * y - z[2] * f / 2}px;width:${z[1] * f}px;height:${z[2] * f}px;background-image:url(${pic(src)})"></i>`; };
  if (t.kind === 'wear') { const src = `cut/wear-${t.id}`, z = SIZE[src], H = Math.min(h * .66, room * .78 * z[2] / z[1]); body = img({ l: -H * z[1] / z[2] / 2, t: -H, w: H * z[1] / z[2], h: H, src: pic(src), extra: '' }, 1, mid, gy + h * .05); }
  else if (t.kind === 'tag') {
    const k = Math.min(room / 420, h / 330), nm = s.long ? 'Marshmallow' : 'Biscuit', url = t.frame ? frameURL(t.frame, nm, 4) : pic('old/tag');
    body = `<div class="board" style="left:${mid}px;top:${h * .43}px;transform:translate(-50%,-50%) scale(${k})"><svg viewBox="0 0 376 112"><path d="M8 4H326L370 56 326 108H8Q4 108 4 102V10Q4 4 8 4Z"/></svg><img src="${pic('kit/head')}" alt=""><img class="fr" data-f="${t.frame ?? ''}" data-n="${nm}" src="${url}" alt=""></div><i class="stake" style="left:${mid - 11 * k - 30 * k}px;top:${h * .43 + 50 * k}px;width:${20 * k}px;height:${gy - h * .43 - 40 * k}px"></i>`;
  } else if (t.kind === 'deck') body = lone(t.big, .86, .5, .47); else if (t.kind === 'chip') body = lone(t.big, .7, .7, .47); else if (t.kind === 'use') body = lone(t.pic, .5, .4, .5);
  else {
    const [list, [cx, cy, span]] = world(s, t); k = Math.min(room / span, h / (span * .94)); if (o.wide) k = Math.min(k, 1.35);
    body = list.map(q => img(q, k, mid - cx * k, gy)).join('');
    if (o.wide) { const back = [['spruce', -500, -40], ['little-cyan', -370, -66]]; body = back.filter(([, x]) => Math.abs(x) > span / 2 + 40).map(([n, x, y]) => img(put_(n, x, y), k * .8, mid, gy)).join('') + body; }
  }
  const hill = o.ground ? 1 - o.ground : .16;
  return `<div class="stage" style="width:${w}px;height:${h}px">${STARS.map(([x, y, r, a]) => `<u style="left:${x}%;top:${y}%;width:${r}px;height:${r}px;opacity:${a}"></u>`).join('')}<svg viewBox="0 0 100 100" preserveAspectRatio="none"><path fill="#6b8fdc" d="M0 ${80 - (hill - .16) * 100}Q28 ${64 - (hill - .16) * 100} 60 ${80 - (hill - .16) * 100}T100 ${84 - (hill - .16) * 100}V100H0Z"/><path fill="#dbe8ff" d="M0 ${86 - (hill - .16) * 100}Q38 ${92 - (hill - .16) * 100} 64 ${88 - (hill - .16) * 100}T100 ${85 - (hill - .16) * 100}V100H0Z"/></svg>${body}${o.over ?? ''}</div>`;
}

const finishes = (s, t) => {
  if (!(['decor'].includes(t.kind) || YARD.includes(t) || LIGHTS.includes(t) || t === STAR) || !s.owned[t.id]) return '';
  const best = s.best[t.id] ?? 0, on = s.trying ?? s.shown[t.id] ?? 0;
  return `<div class="dots">${FINISH.map((n, i) => `<button class="dot${i === on ? ' on' : ''}${i > best ? ' locked' : ''}" aria-label="${n}" data-tip="${i === best + 1 ? `${n}, ${big(t.price * 10 ** TENS[i - 1])} shells` : n}" data-a="finish:${t.id}:${i}" style="--f:${PAINT[i]}"><i${i ? '' : ' style="border:2px solid var(--muted)"'}></i></button>`).join('')}</div>`;
};
/** [what can be pressed, the few words under it]. */
function action(s, t) {
  const short = n => s.shells < n ? `${big(n - s.shells)} more to go` : '', off = 'The site isn\'t answering. Nothing was spent.', wait = 'Still waiting on your last one.';
  if (t.kind === 'once') { const left = t.day - (s.used[t.id] ?? 0); return [go(`Use ${cost(t.price)}`, `use:${t.id}`, { off: !(s.site && !s.pending && left > 0 && s.shells >= t.price) }), !s.site ? off : s.pending ? wait : s.note || (left ? short(t.price) || `${left} left today` : 'No more today')]; }
  if (t.kind === 'project') {
    if (s.built[t.id] || t.put >= t.pot) return t.id !== 'wish' ? ['', 'Built. It stands in your village.'] : s.wished ? ['', s.wished] : [go(`Toss ${cost(5)}`, 'wish', { off: s.shells < 5 }), short(5)];
    const rest = t.pot - t.put - (s.put[t.id] ?? 0), n = s.chip === 'rest' ? rest : +s.chip;
    return [go('Chip in', `chip:${t.id}`, { off: !s.site || s.pending || s.shells < n }), !s.site ? off : s.pending ? wait : s.note || short(n)];
  }
  if (t.kind === 'goal') return t.done ? ['', 'It stands in your village.'] : [go(`Give ${cost(s.share)}`, 'share', { off: !(s.site && !s.pending && s.mine < 10 && s.shells >= s.share) }), !s.site ? off : s.pending ? wait : s.note || (s.mine >= 10 ? 'You\'ve given all ten.' : short(s.share) || `You've given ${s.mine} of 10`)];
  const f = s.trying;
  if (f != null && f > (s.best[t.id] ?? 0)) { const next = (s.best[t.id] ?? 0) + 1; if (f !== next) return ['', `${FINISH[next]} comes first.`]; const c = t.price * 10 ** TENS[f - 1]; return [go(`Buy ${cost(c)}`, `finishbuy:${t.id}`, { off: s.shells < c }), short(c) ? `${FINISH[f]}: ${short(c)}` : FINISH[f]]; }
  if (mine(s, t)) {
    if (t.kind === 'deck' || t.kind === 'chip') { const plain_ = t.kind === 'deck' ? 'Plain cards' : 'Plain chips'; return !inUse(s, t) ? [key('Use', `take:${t.id}`, { color: 'mint' }), ''] : t.price ? [key(plain_, `take:${t.kind}-plain`), 'In use'] : ['', 'In use']; }
    const on = inUse(s, t); return [key(t.kind === 'wear' ? (on ? 'Take off' : 'Wear') : t.kind === 'tag' || t.kind === 'use' ? (on ? 'Turn off' : 'Use') : (on ? 'Put away' : 'Put out'), `toggle:${t.id}`, { color: on ? 'cyan' : 'mint', tip: ['item', 'decor', 'stall'].includes(t.kind) ? 'On Home, Arrange moves it around.' : undefined }), t.kept ? 'No longer sold. Yours to keep.' : ''];
  }
  if (resting(s, t)) return ['', 'Back on Monday'];
  return [go(`Buy ${cost(t.price)}`, `buy:${t.id}`, { off: s.shells < t.price }), short(t.price)];
}
/** The words of what was picked, in parts, so each version can lay them out. */
function told(s, t) {
  const [button, words] = action(s, t), part = (t.put ?? 0) + (s.put[t.id] ?? 0);
  const more = t.kind === 'project' && !(s.built[t.id] || t.put >= t.pot) ? `<div class="pot">${bar(part / t.pot, 'mint')}<span class="mono">${s.site ? `${big(part)} / ${big(t.pot)}` : `Pot of ${big(t.pot)}`}</span></div>${choice([[10, '10'], [50, '50'], [100, '100'], ['rest', 'Rest']], s.chip, 'amount')}`
    : t.kind === 'goal' && !t.done ? `<div class="pot">${bar(s.given / 20, 'amber')}<span class="mono">${s.site ? `${s.given} / 20 shares` : 'Waiting for the site'}</span></div>` : finishes(s, t);
  const who = s.site && t.kind === 'project' && t.names.length && part < t.pot ? `Chipped in: ${t.names.slice(0, 3).join(', ')}${t.names.length > 3 ? ` and ${t.names.length - 3} more` : ''}` : '';
  return { name: t.name, about: t.about, more, who, button, words };
}

/** The room the words and the button take, so the picture gets the rest and the button keeps its place within a group. */
const textRoom = (t, narrow, about) => 120 + (t.kind === 'project' || t.kind === 'goal' ? 205 : t.kind === 'stall' && t.about.length > 90 ? 190 : (['item', 'decor'].includes(t.kind) ? 38 : 0) + (narrow ? 98 : 88));
const PIP = ['The fox owes me a button. The fox says I owe the fox a button. The owl is our lawyer.', 'That one? Last one in the whole north. I\'ve got six more out back.'];
const topbar = s => `<header class="top">${places([['bricks', 'Brick by Brick', 'icon-bricks'], ['games', 'Games', 'icon-games'], ['pantry', 'Pantry', 'icon-pantry'], ['market', 'Snow Market', 'icon-market']], 'market', 'away')}<span class="push"></span>${s.shells < 1e13 ? purse(s.shells) : purse(0).replace(/0(?=<\/div>)/, big(s.shells))}</header>`;
const said_ = s => PIP[s.line % 2];
const picture = (list, on, act, cls = '') => `<nav class="menu ${cls}">${list.map(([id, w, p]) => `<button class="${id === on ? 'on' : ''}" aria-pressed="${id === on}" data-a="${act}:${id}">${small(p)}<span>${w}</span></button>`).join('')}</nav>`;
const found = (s, m) => { const tab = m.find(x => x[0] === s.tab) ?? m[0], group = tab[3].find(g => g[0] === s.group) ?? tab[3][0]; return { tab, group }; };

// ---- Version 1: one picture menu, one shelf.
function shelfPage(s, { narrow, tiny, vast, w, h }) {
  const m = menu(s), { tab } = found(s, m), all = tab[3].flatMap(g => g[3]), t = all.find(x => x.id === s.sel) ?? all[0], q = told(s, t);
  const pad = narrow ? 26 : vast ? 70 : 44, gap = narrow ? 30 : vast ? 80 : 56, side = narrow ? Math.min(360, w * .36) : vast ? 760 : 500, left = w - pad * 2 - gap - side, inner = h - (narrow ? 86 : 114) - (narrow ? 16 : 28);
  const sh = Math.min(side * (vast ? .9 : 1.12), inner - textRoom(t, narrow));
  // As few in a row as still fits without scrolling, so a short shelf has large things on it.
  const roomy = inner - (narrow ? 180 : 250), most = Math.max(4, Math.floor(left / (narrow ? 124 : 150))); let n = most, ph = narrow ? 72 : 92;
  for (let c = 3; c <= most; c++) { const p_ = Math.min(left / c * .62, 190), rows = tab[3].reduce((a, g) => a + Math.ceil(g[3].length / c), 0); if (rows * (p_ + 96) + tab[3].length * 58 <= roomy) { n = c; ph = p_; break; } }
  return `<div class="sm v1" style="padding:${narrow ? '14px 26px 16px' : `22px ${pad}px 28px`}">${topbar(s)}<div class="two" style="grid-template-columns:minmax(0,1fr) ${side}px;gap:${gap}px;height:${inner}px">
    <div class="colu"><div class="pip"><img src="${pic('cut/pip')}" alt=""><div>${title('Open all night')}<p>${said_(s)}</p></div></div>${picture(m, tab[0], 'tab')}
      <div class="col scroll">${tab[3].map(g => `<section>${label(g[1])}<div class="goods" style="--n:${n};--ph:${Math.round(ph)}px">${g[3].map(x => `<button class="good${x.id === t.id ? ' on' : ''}${resting(s, x) ? ' rest' : ''}" aria-pressed="${x.id === t.id}" data-a="sel:${x.id}">${face(x)}<span class="name">${x.name}</span><small>${under(s, x)}</small></button>`).join('')}</div></section>`).join('')}${tab[0] === 'new' ? '<small class="t-muted">Next month, Mr. Walrus is carving something.</small>' : ''}</div></div>
    <div class="shown">${stage(s, t, side, sh)}<div class="about"><h2 class="${q.name.length > 18 ? 'h2' : 'script'}">${q.name}</h2><p>${q.about}</p>${q.more}${q.who ? `<small>${q.who}</small>` : ''}</div><div class="deed">${q.button}<small>${q.words}</small></div></div></div></div>`;
}
// ---- Version 2: two rows that look alike, square slots, nothing scrolls.
function rowsPage(s, { narrow, vast, w, h }) {
  const m = menu(s, 1), { tab, group } = found(s, m), t = group[3].find(x => x.id === s.sel) ?? group[3][0], q = told(s, t);
  const pad = narrow ? 26 : vast ? 70 : 44, gap = narrow ? 28 : vast ? 80 : 56, side = narrow ? Math.min(370, w * .37) : vast ? 820 : 560, right = w - pad * 2 - gap - side, inner = h - (narrow ? 86 : 114) - (narrow ? 16 : 28), text = textRoom(t, narrow);
  const sh = inner - text, count = group[3].length, tall = inner - (narrow ? 240 : 296), g = narrow ? 12 : 18;
  let n = 3, best = 0; for (let c = 3; c <= 8; c++) { const rows = Math.ceil(count / c), size = Math.min((right - g * (c - 1)) / c, (tall - g * (rows - 1)) / rows - 0, vast ? 300 : 236); if (size > best + 1 || c <= count && size >= Math.min(best, 180)) { best = size; n = c; } }
  const cell = Math.floor(Math.max(best, 92)), pipH = Math.min(sh * .36, narrow ? 120 : 190);
  return `<div class="sm v2" style="padding:${narrow ? '14px 26px 16px' : `22px ${pad}px 28px`}">${topbar(s)}<div class="two" style="grid-template-columns:${side}px minmax(0,1fr);gap:${gap}px;height:${inner}px">
    <div class="shown">${stage(s, t, side, sh, { over: `<div class="hello">${title('Open all night')}</div>` })}<div class="about"><h2 class="h2">${q.name}</h2><p>${q.about}</p>${q.more}${q.who ? `<small>${q.who}</small>` : ''}</div><div class="deed">${q.button}<small>${q.words}</small></div></div>
    <div class="colu">${picture(m, tab[0], 'tab')}${picture(tab[3], group[0], 'group', 'second')}<div class="slots" style="grid-template-columns:repeat(${n},${cell}px);gap:${g}px">${group[3].map(x => `<button class="slot${x.id === t.id ? ' on' : ''}${resting(s, x) ? ' rest' : ''}" style="height:${cell}px" aria-pressed="${x.id === t.id}" data-a="sel:${x.id}" data-tip="${esc(x.name)}">${face(x)}${cell >= 150 ? `<span class="name">${x.name}</span>` : ''}<small>${under(s, x)}</small></button>`).join('')}</div>
      <div class="corner"><img src="${pic('cut/pip')}" alt="" style="height:${narrow ? 78 : 118}px"><p>${said_(s)}</p></div></div></div></div>`;
}
// ---- Version 3: a village you stand in, tabs over it, a hotbar under it.
function hotbarPage(s, { narrow, vast, w, h }) {
  const m = menu(s), flat = m.flatMap(x => x[0] === 'new' ? [['new', 'New', 'paper-star', [...new Set(x[3].slice(0, 2).flatMap(g => g[3]))]]] : x[3]), group = flat.find(g => g[0] === s.group) ?? flat.find(g => m.find(x => x[0] === s.tab)?.[3].includes(g)) ?? flat[0];
  const t = group[3].find(x => x.id === s.sel) ?? group[3][0], q = told(s, t), pad = narrow ? 26 : vast ? 70 : 44, W = w - pad * 2, bar_ = narrow ? 92 : 116, tabs = narrow ? 86 : 92, sh = h - (narrow ? 86 : 114) - tabs - bar_ - (narrow ? 44 : 70), pw = narrow ? 330 : vast ? 520 : 430, count = group[3].length, g = narrow ? 6 : 10, cell = Math.min(bar_ * 1.15, (W - g * (count + 1)) / count);
  const over = `<div class="pipin"><img src="${pic('cut/pip')}" alt="" style="height:${Math.min(sh * .3, 170)}px"></div><div class="hello">${title('Open all night')}<p style="max-width:${narrow ? 340 : 310}px">${said_(s)}</p></div><div class="panel" style="width:${pw}px;height:${Math.min(sh - 40, textRoom(t, narrow) + (narrow ? 60 : 74))}px"><div class="about"><h2 class="h2">${q.name}</h2><p>${q.about}</p>${q.more}${q.who ? `<small>${q.who}</small>` : ''}</div><div class="deed">${q.button}<small>${q.words}</small></div></div>`;
  return `<div class="sm v3" style="padding:${narrow ? '14px 26px 16px' : `22px ${pad}px 28px`}">${topbar(s)}<nav class="tabs" style="height:${tabs}px">${flat.map(([id, n, p]) => `<button class="${id === group[0] ? 'on' : ''}" aria-pressed="${id === group[0]}" data-a="group:${id}">${small(p)}<span>${n}</span></button>`).join('')}</nav>
    ${stage(s, t, W, sh, { wide: true, shift: ((narrow ? 90 : 150) - pw - 40) / W / 2, part: (W - pw - (narrow ? 100 : 190)) / W, ground: .8, over })}
    <div class="hot" style="gap:${g}px">${group[3].map(x => `<button class="slot${x.id === t.id ? ' on' : ''}${resting(s, x) ? ' rest' : ''}" style="height:${bar_}px;width:${cell}px" aria-pressed="${x.id === t.id}" data-a="sel:${x.id}" data-tip="${esc(x.name)}">${face(x)}<small>${under(s, x)}</small></button>`).join('')}</div></div>`;
}

const SHOWS = [['usual', 'Browsing'], ['corner', 'Buddy corner'], ['lights', 'Lights'], ['tags', 'Name tags'], ['wear', 'Clothes'], ['cards', 'Cards'], ['chips', 'Chips'], ['spot', 'Village'], ['sky', 'Sky and path'], ['once', 'Use once'], ['project', 'Built together'], ['yours', 'Already yours'], ['short', 'Not enough shells'], ['resting', 'Resting'], ['offline', 'Site off'], ['kept', 'Owns old things'], ['long', 'Longest name']];
PAGE({
  id: 'snow-market', place: 'buddy', title: 'Snow Market', buddyAway: true, shows: SHOWS,
  state: show => {
    const s = { tab: 'corner', group: 'yard', sel: 'fishing', shells: 184000, share: 1800, owned: { sled: 1 }, out: { sled: 1 }, best: {}, shown: {}, used: {}, put: {}, built: {}, deck: 'deck-plain', chips: 'chip-plain', chip: 50, given: 7, mine: 1, site: true, line: 0, tag: '' };
    const at = (tab, group, sel, o = {}) => Object.assign(s, { tab, group, sel }, o);
    ({
      usual: () => at('new', 'month', 'star'), corner: () => at('corner', 'yard', 'fishing'), lights: () => at('corner', 'lights', 'lights'), tags: () => at('wear', 'tags', 't-tactical', { owned: { 't-campfire': 1 }, tag: 't-campfire' }), wear: () => at('wear', 'clothes', 'shades', { owned: { tie: 1 }, out: { tie: 1 } }),
      cards: () => at('games', 'cards', 'deck-dragon', { shells: 4.6e22, owned: { 'deck-campfire': 1, 'deck-bit': 1 }, deck: 'deck-bit' }), chips: () => at('games', 'chips', 'chip-court', { shells: 4.6e22, owned: { 'chip-campfire': 1 }, chips: 'chip-campfire' }),
      spot: () => at('village', 'spot', 'chair'), sky: () => at('village', 'sky', 'moon'), once: () => at('village', 'once', 'firework', { used: { firework: 1, cocoa: 1 } }), project: () => at('village', 'together', 'arch'),
      yours: () => at('corner', 'yard', 'sled', { shells: 9e8, best: { sled: 1 }, shown: { sled: 1 } }), short: () => at('new', 'month', 'star', { shells: 40 }), resting: () => at('corner', 'yard', 'snowman'), offline: () => at('village', 'together', 'bandstand', { site: false }),
      kept: () => at('wear', 'tags', 'k-tag', { kept: 1, tag: 'k-tag' }), long: () => at('new', 'thomas', 's-long', { long: 1, shells: 46400000000 }),
    })[show]?.();
    return s;
  },
  draw(s, shape) {
    const on = s.sel && BY[s.sel]?.kind === 'tag' ? BY[s.sel] : BY[s.tag], nm = s.long ? 'Marshmallow' : 'Biscuit';
    SIGNS[1][1] = on ? `<img class="fr onsign" data-f="${on.frame ?? ''}" data-n="${nm}" src="${on.frame ? frameURL(on.frame, nm, 4) : pic('old/tag')}" alt="${nm}">` : nm;
    return { 1: shelfPage, 2: rowsPage, 3: hotbarPage }[view.version](s, shape);
  },
  on: {
    tab(s, id) { s.tab = id; s.group = s.sel = null; s.trying = null; s.note = ''; s.line++; },
    group(s, id) { s.group = id; s.sel = null; s.trying = null; s.note = ''; s.tab = menu(s).find(m => m[3].some(g => g[0] === id))?.[0] ?? s.tab; },
    sel(s, id) { s.sel = id; s.trying = null; s.note = ''; },
    buy(s, id) { const t = BY[id]; s.shells -= t.price; s.owned[id] = 1; s.sel = id; if (t.kind === 'deck') s.deck = id; else if (t.kind === 'chip') s.chips = id; else if (t.kind === 'tag') s.tag = id; else s.out[id] = 1; },
    toggle(s, id) { const t = BY[id]; if (t.kind === 'tag') s.tag = s.tag === id ? '' : id; else s.out[id] = !s.out[id]; },
    take(s, id) { s[BY[id].kind === 'deck' ? 'deck' : 'chips'] = id; },
    finish(s, id, i) { if (+i <= (s.best[id] ?? 0)) { s.shown[id] = +i; s.trying = null; } else s.trying = +i; },
    finishbuy(s, id) { s.shells -= BY[id].price * 10 ** TENS[s.trying - 1]; s.best[id] = s.shown[id] = s.trying; s.trying = null; },
    amount(s, n) { s.chip = n === 'rest' ? n : +n; s.note = ''; },
    use(s, id) { const t = BY[id]; s.shells -= t.price; s.used[id] = (s.used[id] ?? 0) + 1; s.note = 'Done. It\'s out in the village.'; },
    chip(s, id) { const t = BY[id], rest = t.pot - t.put - (s.put[id] ?? 0), ask = s.chip === 'rest' ? rest : s.chip, took = Math.min(ask, rest); s.shells -= took; s.put[id] = (s.put[id] ?? 0) + took; if (took === rest) s.built[id] = true; s.note = took < ask ? 'The pot needed less. The rest is back in your purse.' : 'Your shells are in the pot.'; },
    share(s) { s.shells -= s.share; s.given += 1; s.mine += 1; s.note = 'Your share is in.'; },
    wish(s) { s.shells -= 5; s.wished = 'May your downloads finish before your tea goes cold.'; },
    away() { say('That page opens here.'); },
  },
});
// The frames move a little: fire, light, an eye that blinks.
if (MOVES) setInterval(() => { const t = (performance.now() / 1000) % 6; for (const e of document.querySelectorAll('.fr[data-f]')) if (e.dataset.f) e.src = frameURL(e.dataset.f, e.dataset.n, 4, Math.floor(t * 8) / 8 + .04); }, 125);
