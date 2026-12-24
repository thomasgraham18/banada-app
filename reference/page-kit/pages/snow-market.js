// Snow Market. Come here to pick a thing and buy it with shells: the thing gets the card and the one coral button.
// Every name and number of a friend or of Thomas's own things here is made up.

// ---- Pieces the kit does not have yet (see the report): drawn pictures, a price, finish and colour dots, a stage.
const svg = (w, h, body) => `data:image/svg+xml;utf8,${encodeURIComponent(`<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 ${w} ${h}" width="${w * 6}" height="${h * 6}" fill="none" stroke-linecap="round" stroke-linejoin="round" stroke-width="2">${body}</svg>`)}`;
const dots = (list, r = 4) => list.map(([x, y, c]) => `<circle cx="${x}" cy="${y}" r="${r}" fill="${c}" stroke="#1f2b6e" stroke-width="1.5"/>`).join('');
const card1 = (x, turn, edge, face) => `<g transform="rotate(${turn} ${x + 13} 26)"><rect x="${x}" y="6" width="26" height="38" rx="4" fill="#0a1130" stroke="${edge}"/>${face}</g>`;
const fan = c => svg(72, 50, card1(8, -14, c, '') + card1(23, 0, c, '') + card1(38, 14, c, `<path d="M51 18v16M44 22l14 8M58 22l-14 8" stroke="${c}"/>`));
const DRAWN = {
  'no-picture': svg(48, 44, `<rect x="6" y="6" width="36" height="32" rx="7" stroke="#5d6792" stroke-dasharray="4 5"/>`),
  'string-lights': svg(64, 40, `<path d="M3 9Q32 32 61 9" stroke="#fff3e0"/>${dots([[11, 20, '#ffb36b'], [25, 26, '#5ef2c2'], [39, 26, '#b49cff'], [53, 20, '#7ff0ff']])}`),
  'aurora-lights': svg(64, 40, `<path d="M3 9Q32 32 61 9" stroke="#fff3e0"/>${dots([[11, 20, '#5ef2c2'], [25, 26, '#7ff0ff'], [39, 26, '#8fc4ff'], [53, 20, '#b49cff']])}`),
  'lantern-row': svg(64, 40, `<path d="M3 7Q32 22 61 7" stroke="#fff3e0"/>${[13, 32, 51].map((x, i) => `<ellipse cx="${x}" cy="${i === 1 ? 24 : 21}" rx="7" ry="9" fill="#ffb36b" stroke="#1f2b6e"/>`).join('')}`),
  'icicle-lights': svg(64, 40, `<path d="M3 14Q32 0 61 14" stroke="#7ff0ff"/><path d="M10 13v16M21 9v9M32 8v18M43 9v9M54 13v16" stroke="#dff6ff" stroke-width="3"/>`),
  'path-lamps': svg(64, 44, `<path d="M16 40V24M48 40V24" stroke="#ffb36b" stroke-width="3"/><path d="M10 24l2-12h8l2 12zM42 24l2-12h8l2 12z" fill="#ffb36b" stroke="#1f2b6e"/><path d="M6 41h52" stroke="#b49cff"/>`),
  'floe-colours': svg(64, 44, [[4, 8, '#7ff0ff'], [36, 12, '#5ef2c2'], [6, 30, '#ffb36b'], [34, 33, '#b49cff']].map(([x, y, c]) => `<path d="M${x} ${y}h24l-4 7H${x + 4}z" fill="${c}" stroke="#1f2b6e"/>`).join('')),
  'run-trail': svg(64, 44, `<path d="M4 37q14 0 19-12t20-13" stroke="#5ef2c2" stroke-width="3"/><path d="M6 43q18 1 24-10t20-13" stroke="#b49cff" stroke-width="3"/><circle cx="52" cy="11" r="7" fill="#7ff0ff" stroke="#1f2b6e"/>`),
  'tag-frame': svg(64, 40, `<rect x="4" y="7" width="56" height="26" rx="6" stroke="#b49cff" stroke-width="3"/><rect x="9" y="12" width="46" height="16" rx="3" stroke="#5ef2c2"/><path d="M19 20h26" stroke="#fff3e0" stroke-width="3"/>`),
  'moon': svg(48, 48, `<path d="M29 5a19 19 0 1 0 12 30A15 15 0 0 1 29 5z" fill="#fff3e0" stroke="#b49cff" stroke-width="3"/>`),
  'snowfall': svg(56, 48, [[14, 12], [38, 17], [22, 33], [45, 37]].map(([x, y]) => `<path d="M${x - 6} ${y}h12M${x - 3} ${y - 5}l6 10M${x + 3} ${y - 5}l-6 10" stroke="#dff6ff"/>`).join('')),
  'paws': svg(56, 44, [[14, 32], [38, 17]].map(([x, y]) => `<g fill="#b9d4ff"><ellipse cx="${x}" cy="${y}" rx="8" ry="7"/><circle cx="${x - 8}" cy="${y - 9}" r="3"/><circle cx="${x}" cy="${y - 12}" r="3"/><circle cx="${x + 8}" cy="${y - 9}" r="3"/></g>`).join('')),
  'bunting': svg(64, 40, `<path d="M3 8Q32 26 61 8" stroke="#fff3e0"/><path d="M8 11l10 3-7 9zM24 17h11l-6 11zM41 17l11-4-3 11z" fill="#5ef2c2" stroke="#1f2b6e"/>`),
  'firework': svg(48, 48, `<g stroke-width="3">${[0, 45, 90, 135, 180, 225, 270, 315].map((a, i) => `<path d="M24 14V5" transform="rotate(${a} 24 24)" stroke="${['#ffb36b', '#b49cff', '#5ef2c2', '#7ff0ff'][i % 4]}"/>`).join('')}</g><circle cx="24" cy="24" r="4" fill="#fff3e0"/>`),
  'sparkler': svg(48, 48, `<path d="M8 44L27 21" stroke="#8a96c8" stroke-width="3"/><path d="M31 5v10M31 23v8M19 17h8M35 17h10M23 9l5 5M40 8l-6 6M40 27l-6-6" stroke="#ffb36b"/><circle cx="31" cy="18" r="3" fill="#fff3e0"/>`),
  'deck-plain': fan('#8a96c8'), 'deck-campfire': fan('#ffb36b'), 'deck-bit': fan('#5ef2c2'), 'deck-kraken': fan('#7ff0ff'), 'deck-drive': fan('#ff7fb8'), 'deck-dragon': fan('#b49cff'), 'deck-roller': fan('#ffe08a'), 'deck-court': fan('#fff3e0'), 'card-backs': fan('#5ef2c2'),
};
for (const [n, u] of Object.entries(DRAWN)) ART[`places/${n}`] = u;

document.head.insertAdjacentHTML('beforeend', `<style>


.mk-shell{display:inline-block!important;width:24px;height:18px;vertical-align:-3px;margin-right:6px}
.win .pick .mk-shell{width:22px;height:17px}
.go .mk-shell{margin:0 -4px 0 0;width:30px;height:23px}
.mk-shelf{display:grid;grid-template-columns:repeat(var(--n),minmax(0,1fr));gap:0 14px;align-items:end}
.mk-shelf>div{display:flex;align-self:stretch}.mk-shelf .pick{justify-content:flex-start!important}
.win .mk-rest .pick img{opacity:.3}
.mk-rows{display:grid;gap:18px}.mk-rows>div{border-bottom:1px solid var(--soft);padding-bottom:12px}
.win .mk-big .pick img:not(.mk-shell){height:168px}
.mk-aisles{display:grid;gap:8px}.narrow .mk-aisles{grid-template-columns:repeat(5,minmax(0,1fr))}
.narrow .mk-aisles .pick{gap:8px;padding:8px!important;min-height:70px}.win .narrow .mk-aisles .pick img{width:46px;height:44px}
.narrow .mk-side{position:sticky;top:8px}
.mk-subject{display:flex;flex-direction:column;align-items:center;text-align:center;gap:10px}
.mk-stage{position:relative;width:100%;flex:none;overflow:hidden}
.mk-stage img{position:absolute;transform:translate(-50%,-100%)}
.mk-stage .ledge{position:absolute;left:4%;right:4%;bottom:6px}
.mk-dots{display:flex;gap:4px;justify-content:center;align-items:center;min-height:36px}
.win .mk-dot{width:30px;height:30px;border-radius:50%;border:2px solid transparent;display:grid;place-items:center}
.mk-dot i{width:20px;height:20px;border-radius:50%;background:var(--f)}
.win .mk-dot.on{border-color:var(--cyan)}.mk-dot.locked i{opacity:.4}
</style>`);
const coins = n => `${art('shell', 0, 'mk-shell')}${amount(n)}`;

// ---- What is sold, from the app's code. Words and prices are the app's.
const T = (id, name, pic, price, about, extra = {}) => ({ id, name, pic, price, about, kind: 'item', ...extra });
const WEAR = [
  T('scarf', 'Aurora scarf', 'aurora-scarf', 450, 'Knitted from a bit of northern light. Mint at one end, violet at the other.', { worn: 'scarf' }),
  T('muffs', 'Earmuffs', 'earmuffs', 250, 'Warm ears, and an excuse for not having heard you.', { worn: 'muffs' }),
  T('shades', 'Snow shades', 'snow-shades', 300, 'For bright snow, and for looking like nothing happened.', { worn: 'shades' }),
  T('tie', 'Bow tie', 'bow-tie', 200, 'For the blackjack table, or a very formal update.', { worn: 'tie' }),
];
const CORNER = [
  T('sled', 'Little sled', 'sled', 600, 'Leans against the igloo, ready for a hill nobody has found yet.'),
  T('snowman', 'Tiny snowman', 'snowman', 350, 'Smaller than your buddy, which is the point.'),
  T('lights', 'String lights', 'string-lights', 500, 'A row of little lamps over the igloo.', { at: 'dome' }),
  T('lanterns', 'Paper lanterns', 'lantern-row', 600, 'Fewer, bigger, warmer. Paper lanterns over the igloo.', { at: 'dome' }),
  T('aurora', 'Aurora lights', 'aurora-lights', 700, 'A string that borrowed its colours from the sky.', { at: 'dome' }),
  T('icicles', 'Icicle lights', 'icicle-lights', 550, 'Cold little drips of light along the roof.', { at: 'dome' }),
  T('lamps', 'Path lamps', 'path-lamps', 400, 'Two little lamps to find the door by.'),
  T('fishing', 'Fishing hole', 'fishing-hole', 900, 'A quiet spot by the igloo, with a rod and no hurry at all.'),
];
const STAR = T('star', 'Paper star', 'paper-star', 800, 'Folded from the brightest paper in the igloo. It goes on top. It insists.', { at: 'top', month: true });
const D = (id, name, pic, price, about, at) => T(id, name, pic, price, about, { kind: 'decor', at });
const SPOT = [
  D('flag', 'Door flag', 'flag-mint', 250, 'A pennant in your buddy\'s own glow. It says somebody lives here.'),
  D('spruce', 'Little spruce', 'spruce', 300, 'Knee high and very serious about it.'),
  D('snowlantern', 'Snow lantern', 'snow-lantern', 350, 'A heap of snowballs with a light tucked inside.'),
  D('chimney', 'Chimney smoke', 'stovepipe', 400, 'A curl of smoke, so friends know the kettle is on.', 'top'),
  D('vane', 'Fish vane', 'vane-fish', 450, 'Points wherever the wind goes. The fish has opinions.', 'top'),
  D('stones', 'Stacked stones', 'stone-stack', 300, 'Five stones, balanced. Nobody breathe.'),
  D('chair', 'Deck chair', 'deck-chair', 350, 'For watching the others work.'),
  D('rack', 'Fish rack', 'fish-rack', 400, 'Three fish out to dry. Counted daily.'),
  D('window', 'Ice window', 'ice-window', 300, 'A round window that glows when you are in.'),
  D('fort', 'Snow fort', 'snow-fort', 500, 'A low wall and a flag. Ready for anything.'),
];
const SKY = [
  D('moon', 'Paper moon', 'moon', 500, 'Hung a little crooked, on purpose.', 'sky'),
  D('snowfall', 'Snowfall', 'snowfall', 600, 'A few slow flakes. Never enough to shovel.', 'sky'),
  D('balloon', 'Hot air balloon', 'balloon', 900, 'Drifts over now and then. Nobody knows whose it is.', 'sky'),
  D('terns', 'Passing terns', 'tern', 450, 'Five of them, always going somewhere.', 'sky'),
  D('boardwalk', 'Boardwalk', 'boardwalk', 500, 'Planks from igloo to igloo. Dry feet for all.'),
  D('paws', 'Paw prints', 'paws', 350, 'Somebody walked through. Recently.'),
  D('bunting', 'Bunting', 'bunting', 700, 'Little flags strung from one igloo to the next.', 'dome'),
];
// Floe colours and the Snow Run trail are only shown to those who have them: their games are put away.
const EXTRAS = [
  T('backs', 'Card backs', 'card-backs', 300, 'Aurora backs on the cards, in Igloo 21 and in Igloo Hold\'em.', { kind: 'use' }),
  T('tag', 'Name tag frame', 'tag-frame', 250, 'A neon frame around your buddy\'s name in the sidebar.', { kind: 'use' }),
  T('chips', 'Ice chips', 'ice-chips', 350, 'The chips used at the Igloo Hold\'em table, cut from ice. They don\'t melt.', { kind: 'use' }),
  T('floe', 'Floe colours', 'floe-colours', 400, 'Your floe in Polar Pulse in any of the four glows.', { kind: 'use', shelved: true }),
  T('trail', 'Snow Run trail', 'run-trail', 400, 'Your buddy leaves a glowing trail on the ice in Snow Run.', { kind: 'use', shelved: true }),
];
const K = (id, name, pic, price, about) => T(id, name, pic, price, about, { kind: 'deck' });
const DECKS = [
  K('plain', 'Plain cards', 'deck-plain', 0, 'The ones everybody starts with.'),
  K('campfire', 'Campfire Nights', 'deck-campfire', 1e9, 'Warm embers for late nights.'),
  K('bit', '8-Bit', 'deck-bit', 1e12, 'Pixel suits and pixel numbers on a black screen.'),
  K('kraken', 'Under the Kraken', 'deck-kraken', 1e15, 'Deep water, glowing suits, and the Kraken on the back.'),
  K('drive', 'Night Drive', 'deck-drive', 1e18, 'Sunset stripes and a neon grid.'),
  K('dragon', 'Dragon Keep', 'deck-dragon', 1e21, 'Carved stone, with the elder dragon guarding the back.'),
  K('roller', 'High Roller', 'deck-roller', 1e24, 'Ivory and gold.'),
  K('court', 'Buddy Court', 'deck-court', 1e27, 'Your buddy is the Jack, Queen and King. Mr. Walrus takes the Ace.'),
];
const O = (id, name, pic, price, day, about) => T(id, name, pic, price, about, { kind: 'once', day });
const ONCE = [
  O('firework', 'Firework', 'firework', 40, 3, 'Bursts over the village for everyone inside right now.'),
  O('skylantern', 'Sky lantern', 'sky-lantern', 60, 1, 'Floats up from your igloo and stays out until midnight.'),
  O('sparkler', 'Sparkler', 'sparkler', 20, 3, 'Your buddy holds it for an hour and feels important.'),
  O('cocoa', 'Round of cocoa', 'cocoa', 80, 1, 'A warm mug by every friend\'s door for the evening, from you.'),
];
const P_ = (id, name, pic, pot, put, names, about) => T(id, name, pic, 0, about, { kind: 'project', pot, put, names });
const PROJECTS = [
  P_('arch', 'Village gate', 'gate', 2000, 1240, ['Kim', 'Riley', 'Sam'], 'An arch at the end of the path, with the village\'s name on a board.'),
  P_('greatspruce', 'The great spruce', 'great-spruce', 4000, 380, ['Sam'], 'One big tree in the middle. Each friend hangs one bauble in their glow.'),
  P_('bell', 'Village bell', 'bell', 3000, 0, [], 'Swings once when a friend comes inside.'),
  P_('bandstand', 'Bandstand', 'bandstand', 3500, 3420, ['Kim', 'Alexandria-Rose', 'Riley', 'Sam', 'Jo', 'Maximilian'], 'Lights up when somebody is playing music.'),
  P_('walrus', 'Snow Walrus', 'snow-walrus', 2500, 900, ['Jo'], 'Mr. Walrus, in snow. He says it looks nothing like him.'),
  P_('wish', 'Wishing hole', 'wishing-hole', 1500, 1500, ['Kim', 'Sam'], 'Toss in 5 shells a day and get a wish back.'),
];
const G = (id, name, pic, about, done) => T(id, name, pic, 0, about, { kind: 'goal', done });
const GOALS = [
  G('harbour', 'The old harbour', 'harbour', 'The old harbour, with a boat in it again. It stands for everyone once it\'s raised.'),
  G('lighthouse', 'Isla\'s lighthouse', 'lighthouse', 'Isla\'s lighthouse, so nobody comes home in the dark.', true),
];
// Thomas's own things. Their pictures come from his stall, so these borrow ours. Names are made up.
const S = (id, name, pic, price, about, sky) => T(id, name, pic, price, about, { kind: 'stall', at: sky ? 'sky' : undefined });
const THOMAS = [
  S('s-drum', 'Frozen drum', 'bandstand', 650, 'It only plays in B flat. Nobody minds.'),
  S('s-lamp', 'Harbour lamp', 'lighthouse', 1200, 'Pocket sized. Guides very small boats.'),
  S('s-lantern', 'Night lantern', 'sky-lantern', 900, 'Hangs over the igloo and hums.', true),
];
const LONG = S('s-long', 'The Extremely Long Sleigh Of Sams', 'sled', 46400000000, 'So long that it has to be parked in two goes, and the back half still says it was never told where the front half went. Ask Sam. Sam knows.');

const FINISH = ['Plain', 'Frosted', 'Copper', 'Silver', 'Gold', 'Ember', 'Midnight', 'Aurora', 'Banadium'];
const PAINT = ['transparent', '#c2e0ff', '#d27442', '#a4a9b2', '#f4c24a', '#ff6a3c', '#4a55b0', 'linear-gradient(135deg,#5ef2c2,#b49cff)', 'linear-gradient(135deg,#fff3e0,#7ff0ff,#ff7fb8)'];
const TENS = [6, 14, 23, 32, 41, 50, 60, 70];
const GLOWS = [['Cyan', '#7ff0ff'], ['Mint', '#5ef2c2'], ['Amber', '#ffb36b'], ['Violet', '#b49cff']];
const AISLES = [['new', 'New', 'market-stall'], ['wear', 'Wear', 'aurora-scarf'], ['yard', 'Yard', 'igloo-awake'], ['games', 'Games', 'igloo-21'], ['village', 'Village', 'gate']];
const RESTS = ['muffs', 'snowman', 'icicles', 'backs', 'spruce', 'stones', 'fort', 'snowfall', 'paws'];
const BACK = ['scarf', 'sled', 'aurora', 'floe', 'flag', 'chimney', 'chair', 'moon', 'boardwalk'];
/** The app says shells past a million in words; the kit's amount() stops at trillion. */
const big = m => { const n = +m.toPrecision(3); return n >= 1e15 ? `${+(n / 10 ** (Math.floor(Math.log10(n) / 3) * 3)).toFixed(1)} ${['quadrillion', 'quintillion', 'sextillion', 'septillion', 'octillion'][Math.floor(Math.log10(n) / 3) - 5] ?? `× 10^${Math.floor(Math.log10(n))}`}` : amount(n >= 1e6 ? n : m); };
const cost_ = n => `${art('shell', 0, 'mk-shell')}${big(n)}`;

const sections = s => {
  const thomas = s.nostall ? [] : s.long ? [LONG, ...THOMAS] : THOMAS;
  return {
    new: [['New in December', [STAR]], ['From Thomas', thomas.concat(s.owned['s-gone'] ? [S('s-gone', 'Tin whistle', 'no-picture', 500, '')] : [])]],
    wear: [['', WEAR]],
    yard: [['By the igloo', CORNER.concat(s.owned.star ? [STAR] : [])], ['Your spot', SPOT], ['Sky and path', SKY]],
    games: [['Extras', EXTRAS.filter(t => !t.shelved || s.owned[t.id])], ['Card decks', DECKS]],
    village: [['Raising together', GOALS], ['Projects', PROJECTS], ['Use once', ONCE]],
  }[s.aisle].filter(([, l]) => l.length);
};
const resting = (s, t) => RESTS.includes(t.id) && !s.owned[t.id];
const mine = (s, t) => t.id === 'plain' || !!s.owned[t.id];
const inUse = (s, t) => t.kind === 'deck' ? s.deck === t.id : !!s.out[t.id];

/** The small line under a thing on the shelf. */
function under(s, t) {
  if (t.kind === 'once') return `${cost_(t.price)}`;
  if (t.kind === 'project') return t.put >= t.pot || s.built[t.id] ? '<span class="t-mint">Built</span>' : s.site ? `${amount(t.put + (s.put[t.id] ?? 0))} / ${amount(t.pot)}` : `Pot of ${amount(t.pot)}`;
  if (t.kind === 'goal') return t.done ? '<span class="t-mint">Standing</span>' : s.site ? `${s.given} of 20` : 'Waiting';
  if (mine(s, t)) return inUse(s, t) ? `<span class="t-mint">${t.worn ? 'Wearing' : t.kind === 'deck' || t.kind === 'use' ? 'In use' : 'Out'}</span>` : '<span class="t-muted">Yours</span>';
  if (resting(s, t)) return '<span class="t-muted">Monday</span>';
  return `${BACK.includes(t.id) ? '<span class="t-amber">Back again</span><br>' : ''}<span class="${s.shells < t.price ? 't-muted' : ''}">${cost_(t.price)}</span>`;
}

/** Width over height of the pictures that stand in a yard, so none runs into its neighbour. */
const SHAPE = { sled: 1.7, snowman: .83, 'fishing-hole': 1.36, 'paper-star': .67, 'flag-mint': .7, spruce: .68, 'snow-lantern': 1.04, stovepipe: .72, 'vane-fish': 1.49, 'stone-stack': .84, 'deck-chair': .86, 'fish-rack': 1.12, 'ice-window': .96, 'snow-fort': 1.26, balloon: .7, tern: 2.4, boardwalk: 1.97, moon: 1, snowfall: 1.17, paws: 1.27, bunting: 1.6, 'string-lights': 1.6, 'aurora-lights': 1.6, 'lantern-row': 1.6, 'icicle-lights': 1.6, 'path-lamps': 1.45, bandstand: 1.07, lighthouse: .67, 'sky-lantern': .54 };
const tallness = t => t.at === 'sky' || t.worn || t.kind === 'deck' || t.kind === 'use' || t.kind === 'once' || t.kind === 'project' || t.kind === 'goal' || t.id === 's-gone' ? 1 : t.at ? .88 : .68;
/** The thing on its stage, a box 1.45 wide for every 1 high. h: its height. */
function stage(s, t, h) {
  const W = 1.45;
  const at = (name, x, y, tall, extra = '') => `<img src="${artAt(name)}" alt="" style="left:${x}%;top:${y}%;height:${tall * h / 100}px;${extra}">`;
  /* As tall as asked, or less if that would be wider than `wide` % of the box. */
  const fit = (name, x, y, tall, wide) => at(name, x, y, Math.min(tall, wide * W / (SHAPE[name] ?? 1)));
  let body;
  if (t.worn) {
    const k = { muffs: [50, 60, 50], shades: [47, 66, 19], tie: [48, 100, 22], scarf: [52, 104, 40] }[t.worn];
    body = at('kit/head', 50, 94, 80) + at(t.pic, k[0], k[1], k[2]);
  } else if (t.id === 's-gone') body = at('no-picture', 50, 90, 62);
  else if (t.kind === 'deck' || t.kind === 'use') body = at(t.pic, 50, 84, 68);
  else if (t.kind === 'once' || t.kind === 'project' || t.kind === 'goal') body = at(t.pic, 50, 96, 90, t.kind === 'project' && t.put < t.pot ? `opacity:${.4 + .6 * t.put / t.pot}` : '');
  else {
    /* The buddy stands here with the thing; the app takes it off the signpost on this page. */
    const house = (x, tall = 46) => at('igloo-awake', x, 96, tall);
    body = t.at === 'dome' ? house(40, 52) + fit(t.pic, 40, 72, 30, 42) : t.at === 'top' ? house(40, 52) + fit(t.pic, 40, 48, 36, 24)
      : t.at === 'sky' ? house(29) + fit(t.pic, 62, 46, 38, 32) : house(21, 36) + fit(t.pic, 59, 96, 58, 27);
    body += t.at === 'dome' || t.at === 'top' ? at('kit/fox', 84, 96, 36) : at('kit/fox', 90, 96, 25);
  }
  // Things that stand on the ground need no sky over them.
  return `<div style="overflow:hidden;display:flex;align-items:flex-end;height:${Math.round(h * tallness(t))}px"><div class="mk-stage" style="height:${h}px;width:${Math.round(h * W)}px">${body}<div class="ledge"></div></div></div>`;
}

/** Finish dots, only on what can have one and is yours. */
const finishes = (s, t) => {
  if (!(t.kind === 'decor' || CORNER.includes(t) || t === STAR) || !s.owned[t.id]) return '';
  const best = s.best[t.id] ?? 0, on = s.trying ?? s.shown[t.id] ?? 0;
  return `<div class="mk-dots">${FINISH.map((n, i) => `<button class="mk-dot${i === on ? ' on' : ''}${i > best ? ' locked' : ''}" aria-label="${n}" data-tip="${i === best + 1 ? `${n}, ${big(t.price * 10 ** TENS[i - 1])} shells` : n}" data-a="finish:${t.id}:${i}" style="--f:${PAINT[i]}"><i${i ? '' : ' style="border:2px solid var(--muted)"'}></i></button>`).join('')}</div>`;
};

/** What can be done, and the few words under it. */
function action(s, t) {
  const short = n => s.shells < n ? `${big(n - s.shells)} more to go.` : '';
  const muted = w => [`<span class="t-muted">${w}</span>`, ''];
  if (t.kind === 'once') {
    const left = t.day - (s.used[t.id] ?? 0), can = s.site && !s.pending && left > 0 && s.shells >= t.price;
    return [go(`Use ${art('shell', 0, 'mk-shell')}${t.price}`, `use:${t.id}`, { off: !can }), !s.site ? 'The site isn\'t answering. Nothing was spent.' : s.pending ? 'Still waiting on your last one.' : s.note || (left ? short(t.price) || `${left} left today` : 'No more today.')];
  }
  if (t.kind === 'project') {
    if (s.built[t.id] || t.put >= t.pot) {
      if (t.id !== 'wish') return ['<span class="mono t-mint">Built</span>', ''];
      return s.wished ? muted('One wish a day.') : [go(`Toss ${art('shell', 0, 'mk-shell')}5`, 'wish', { off: s.shells < 5 }), short(5)];
    }
    const rest = t.pot - t.put - (s.put[t.id] ?? 0), n = s.chip === 'rest' ? rest : +s.chip;
    const why = !s.site ? 'The site isn\'t answering. Nothing was spent.' : s.pending ? 'Still waiting on your last one.' : s.note || short(n);
    return [go('Chip in', `chip:${t.id}`, { off: !s.site || s.pending || s.shells < n }), why];
  }
  if (t.kind === 'goal') {
    if (t.done) return ['<span class="mono t-mint">Stands in your village</span>', ''];
    const cost = s.share, can = s.site && !s.pending && s.mine < 10 && s.shells >= cost;
    return [go(`Give share ${cost_(cost)}`, 'share', { off: !can }), !s.site ? 'The site isn\'t answering. Nothing was spent.' : s.pending ? 'Still waiting on your last one.' : s.note || (s.mine >= 10 ? 'You\'ve given all ten.' : short(cost) || `You've given ${s.mine} of 10.`)];
  }
  if (t.id === 's-gone') return muted('Yours. Its picture isn\'t here yet.');
  const fin = s.trying;
  if (fin != null && fin > (s.best[t.id] ?? 0)) {
    const next = (s.best[t.id] ?? 0) + 1;
    if (fin !== next) return muted(`${FINISH[next]} comes first.`);
    const cost = t.price * 10 ** TENS[fin - 1];
    return [go(`Buy ${cost_(cost)}`, `finishbuy:${t.id}`, { off: s.shells < cost }), short(cost) ? `${FINISH[fin]}: ${short(cost)}` : FINISH[fin]];
  }
  if (mine(s, t)) {
    if (t.kind === 'deck') return s.deck !== t.id ? [key('Use deck', `deck:${t.id}`, { color: 'mint' }), ''] : t.id === 'plain' ? ['<span class="mono t-mint">In use</span>', ''] : [key('Plain cards', 'deck:plain'), '<span class="t-mint">In use</span>'];
    const on = !!s.out[t.id], words = t.worn ? (on ? 'Take off' : 'Wear') : t.kind === 'use' ? (on ? 'Turn off' : 'Use') : (on ? 'Put away' : 'Put out');
    const since = t.month && on ? 'By your igloo since December 3.' : '';
    return [key(words, `toggle:${t.id}`, { color: on ? 'cyan' : 'mint', tip: !t.worn && t.kind !== 'use' ? 'On Home, Arrange moves it around.' : undefined }), since];
  }
  if (resting(s, t)) return muted('Back on Monday.');
  return [go(`Buy ${cost_(t.price)}`, `buy:${t.id}`, { off: s.shells < t.price }), short(t.price)];
}

function subject(s, t, { narrow, h, vast }) {
  const tall = Math.round(narrow ? Math.min(h - 300, 500) : Math.min(h - 232, (vast ? 690 : 580) - (s.aisle === 'yard' ? 80 : s.aisle === 'new' ? 40 : 0))), inside = narrow ? 300 : vast ? 690 : 436;
  const extra = t.kind === 'project' && !(s.built[t.id] || t.put >= t.pot)
    ? `<div style="width:100%;display:grid;gap:10px;justify-items:center"><div style="width:80%">${bar((t.put + (s.put[t.id] ?? 0)) / t.pot, 'mint')}</div><span class="mono">${s.site ? `${amount(t.put + (s.put[t.id] ?? 0))} / ${amount(t.pot)}` : `Pot of ${amount(t.pot)}`}</span>${choice([[10, '10'], [50, '50'], [100, '100'], ['rest', 'Rest']], s.chip, 'amount')}</div>`
    : t.kind === 'goal' && !t.done ? `<div style="width:100%;display:grid;gap:10px;justify-items:center"><div style="width:80%">${bar(s.given / 20, 'amber')}</div><span class="mono">${s.site ? `${s.given} of 20 shares` : 'Waiting for the site.'}</span></div>`
      : t.id === 'floe' && s.out.floe ? `<div class="mk-dots">${GLOWS.map(([n, c]) => `<button class="mk-dot${s.glow === n ? ' on' : ''}" aria-label="${n}" data-tip="${n}" data-a="glow:${n}" style="--f:${c}"><i></i></button>`).join('')}</div>` : finishes(s, t);
  const who = !s.site ? '' : t.kind === 'project' && t.names.length ? `<small class="t-muted">Chipped in: ${t.names.join(', ')}</small>` : t.kind === 'goal' && !t.done ? '<small class="t-muted">Given by Kim, Riley, Sam</small>' : t.id === 'wish' && s.wished ? `<p>${s.wished}</p>` : '';
  const about = t.kind === 'goal' && !t.done ? `${t.about}` : t.about;
  const [button, words] = action(s, t);
  // What the words under the picture take, so the picture gives way to them and never to the button.
  const [per, perName] = narrow ? [34, 20] : [50, 30], lines = (words, n) => Math.ceil(words.length / n);
  const fixed = lines(t.name, perName) * 34 + lines(about, per) * 25 + (extra ? (t.kind === 'project' ? 125 : t.kind === 'goal' ? 56 : 48) : 0)
    + (who ? lines(who.replace(/<[^>]+>/g, ''), per + 4) * 22 + 12 : 0) + 72 + 24 + 4 * 12 + 24;
  const room = Math.round(Math.max(80, Math.min((tall - fixed) / tallness(t), inside / 1.45)));
  // The button and its words keep their place whatever is picked.
  return card(`<div class="mk-subject" style="height:${tall}px">
    <div style="flex:1;min-height:0;display:flex;flex-direction:column;justify-content:center;align-items:center;gap:12px;width:100%">${stage(s, t, room)}<h2 class="h2">${t.name}</h2><p>${about}</p>${extra}${who}</div>
    <div style="height:72px;display:flex;align-items:center;justify-content:center;flex:none">${button}</div>
    <small style="height:24px;flex:none">${words}</small></div>`);
}

PAGE({
  id: 'snow-market', place: 'buddy', title: 'Snow Market', buddyAway: true,
  shows: [['usual', 'Browsing'], ['yard', 'Yard'], ['short', 'Not enough'], ['yours', 'Yours, with finishes'], ['resting', 'Resting'], ['wear', 'Wear'], ['games', 'Games and decks'], ['once', 'Use once'], ['project', 'Project'], ['together', 'Raising together'], ['wish', 'Wishing hole'], ['offline', 'Site off'], ['waiting', 'Waiting'], ['nostall', 'Nothing from Thomas'], ['nopic', 'Picture missing'], ['huge', '46.4 billion'], ['long', 'Longest name']],
  state: show => {
    const s = { aisle: 'new', sel: 'star', shells: 2450, share: 1800, owned: { sled: 1 }, out: { sled: 1 }, best: {}, shown: {}, used: {}, put: {}, built: {}, deck: 'plain', chip: 50, given: 7, mine: 1, site: true, glow: 'Cyan' };
    const at = (aisle, sel, o = {}) => Object.assign(s, { aisle, sel }, o);
    ({
      yard: () => at('yard', 'fishing'),
      short: () => at('new', 'star', { shells: 40 }),
      yours: () => at('yard', 'sled', { shells: 900000000, best: { sled: 0 }, owned: { sled: 1, flag: 1, chair: 1 }, out: { sled: 1, flag: 1 } }),
      resting: () => at('yard', 'snowman'),
      wear: () => at('wear', 'shades', { owned: { tie: 1 }, out: { tie: 1 } }),
      games: () => at('games', 'kraken', { owned: { campfire: 1, floe: 1 }, out: { floe: 1 }, deck: 'campfire' }),
      once: () => at('village', 'firework', { used: { firework: 1, cocoa: 1 } }),
      project: () => at('village', 'bandstand'),
      together: () => at('village', 'harbour'),
      wish: () => at('village', 'wish'),
      offline: () => at('village', 'arch', { site: false }),
      waiting: () => at('village', 'skylantern', { pending: true }),
      nostall: () => at('new', 'star', { nostall: true }),
      nopic: () => at('new', 's-gone', { owned: { 's-gone': 1 } }),
      huge: () => at('yard', 'sled', { shells: 46400000000, share: 46400000000, owned: { sled: 1 }, best: { sled: 1 }, shown: { sled: 1 }, trying: 2 }),
      long: () => at('new', 's-long', { long: true, shells: 46400000000 }),
    })[show]?.();
    return s;
  },
  draw(s, shape) {
    const { narrow, vast, w } = shape;
    const top = [places([['bricks', 'Brick by Brick', 'brick-stack'], ['games', 'Games', 'igloo-21'], ['pantry', 'Pantry', 'treat-jar'], ['market', 'Snow Market', 'market-stall']], 'market', 'away'), purse(s.shells)];
    const aisles = `<div class="mk-aisles">${AISLES.map(([id, n, p]) => pick(p, n, '', `aisle:${id}`, { on: s.aisle === id })).join('')}</div>`;
    const list = sections(s), all = list.flatMap(([, l]) => l), t = all.find(x => x.id === s.sel) ?? all[0];
    const room = narrow ? w - 52 - 390 - 36 : vast ? w - 140 - 250 - 780 - 168 : w - 88 - 200 - 520 - 112;
    const few = s.aisle === 'new' || s.aisle === 'wear', n = few ? (vast ? 4 : s.aisle === 'wear' || room < 560 ? 2 : 3) : Math.max(2, Math.min(6, Math.floor(room / (vast ? 200 : 160))));
    const rows = l => { const out = []; for (let i = 0; i < l.length; i += n) out.push(`<div><div class="mk-shelf" style="--n:${n}">${l.slice(i, i + n).map(x => `<div class="${resting(s, x) ? 'mk-rest' : ''}">${pick(x.pic, x.name, under(s, x), `sel:${x.id}`, { on: x.id === t.id, up: true })}</div>`).join('')}</div></div>`); return `<div class="mk-rows${few && !narrow ? ' mk-big' : ''}">${out.join('')}</div>`; };
    const shelves = list.map(([head, l]) => head ? section(head, rows(l)) : rows(l)).join('')
      + (s.aisle === 'new' ? '<small class="t-muted">Next month, Mr. Walrus is carving something.</small>' : '');
    return page(...top, columns([column(aisles, 'wide'), column(shelves), column(subject(s, t, shape), 'mk-side')], '200px minmax(0,1fr) 520px', { vast: '250px minmax(0,1fr) 780px', narrow: 'minmax(0,1fr) 390px' }));
  },
  on: {
    aisle(s, id) { s.aisle = id; s.sel = null; s.trying = null; s.note = ''; },
    sel(s, id) { s.sel = id; s.trying = null; s.note = ''; },
    buy(s, id) {
      const t = sections(s).flatMap(([, l]) => l).find(x => x.id === id);
      s.shells -= t.price; s.owned[id] = 1; s.sel = id;
      if (t.kind === 'deck') s.deck = id; else s.out[id] = 1;
    },
    toggle(s, id) { s.out[id] = !s.out[id]; },
    deck(s, id) { s.deck = id; },
    finish(s, id, i) { if (+i <= (s.best[id] ?? 0)) { s.shown[id] = +i; s.trying = null; } else s.trying = +i; },
    finishbuy(s, id) { const t = sections(s).flatMap(([, l]) => l).find(x => x.id === id); s.shells -= t.price * 10 ** TENS[s.trying - 1]; s.best[id] = s.shown[id] = s.trying; s.trying = null; },
    glow(s, g) { s.glow = g; },
    amount(s, n) { s.chip = n === 'rest' ? n : +n; s.note = ''; },
    use(s, id) { const t = ONCE.find(x => x.id === id); s.shells -= t.price; s.used[id] = (s.used[id] ?? 0) + 1; s.note = 'Done. It\'s out in the village.'; },
    chip(s, id) {
      const t = PROJECTS.find(x => x.id === id), rest = t.pot - t.put - (s.put[id] ?? 0), ask = s.chip === 'rest' ? rest : s.chip, took = Math.min(ask, rest);
      s.shells -= took; s.put[id] = (s.put[id] ?? 0) + took; if (took === rest) s.built[id] = true;
      s.note = took < ask ? 'The pot needed less. The rest is back in your purse.' : 'Your shells are in the pot.';
    },
    share(s) { s.shells -= s.share; s.given += 1; s.mine += 1; s.note = 'Your share is in.'; },
    wish(s) { s.shells -= 5; s.wished = 'May your downloads finish before your tea goes cold.'; },
    away() { say('That page opens here.'); },
  },
});
