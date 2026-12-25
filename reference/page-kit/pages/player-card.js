// The player card: one card for your own buddy and for a friend's, opened over whatever page you are on.
const BOX={'kit/pc/alien-happy': [343, 551, 1], 'kit/pc/alien-hat-chef_hat': [262, 470, 1], 'kit/pc/alien-hat-explorer_cap': [267, 467, 1], 'kit/pc/alien-hat-goggles': [320, 570, 1], 'kit/pc/alien-hat-lantern': [320, 570, 1], 'kit/pc/alien-hat-scarf': [320, 570, 1], 'kit/pc/alien-hat-toque': [272, 467, 1], 'kit/pc/alien-hat-visor': [320, 570, 1], 'kit/pc/alien-idle': [320, 570, 1], 'kit/pc/alien-wave': [366, 558, 1], 'kit/pc/dragon-happy': [631, 570, 1.05], 'kit/pc/dragon-idle': [537, 567, 1.05], 'kit/pc/dragon-wave': [484, 570, 1.05], 'kit/pc/fox-happy': [657, 639, 0.86], 'kit/pc/fox-idle': [594, 635, 0.86], 'kit/pc/fox-scarf': [594, 635, 0.86], 'kit/pc/fox-wave': [597, 611, 0.86], 'kit/pc/owl-happy': [538, 581, 0.62], 'kit/pc/owl-idle': [439, 601, 0.62], 'kit/pc/owl-sleep': [564, 444, 0.62], 'kit/pc/owl-wave': [496, 605, 0.62], 'kit/pc/penguin-happy': [508, 530, 0.5], 'kit/pc/penguin-idle': [436, 529, 0.5], 'kit/pc/penguin-wave': [508, 550, 0.5]};
const BADGES = { ice: { 1: 'kit/pc/lvl-ice-1', 10: 'kit/pc/lvl-ice-10', 25: 'kit/pc/lvl-ice-25', 50: 'kit/pc/lvl-ice-50' }, griffin: { 1: 'kit/pc/lvl-griffin-10' }, walrus: { 50: 'kit/pc/lvl-walrus-50' } };
const G = { mint: '#5ef2c2', violet: '#b49cff', cyan: '#7ff0ff', amber: '#ffb36b' };
const HATS = [['toque', 'hat-toque', 'Toque', 'First pack installed'], ['scarf', 'hat-scarf', 'Scarf', 'Played with three friends'], ['lantern', 'hat-lantern', 'Lantern', 'Opened Banada while the server was off'], ['chef_hat', 'hat-chef', 'Chef hat', "Had 5 different friends' buddies over"], ['explorer_cap', 'hat-explorer', 'Explorer cap', 'Sent your buddy to 5 different friends'], ['visor', 'hat-visor', 'Visor', "Won a Hold'em game against three or more friends"]];
const WORN = { toque: 'kit/pc/alien-hat-toque', scarf: 'kit/pc/alien-hat-scarf', lantern: 'kit/pc/alien-hat-lantern', chef_hat: 'kit/pc/alien-hat-chef_hat' };
const CUPS = { gold: 'trophy-cup-gold', silver: 'trophy-cup-silver', bronze: 'trophy-cup-bronze' };
const IDEAS = ['Truffle', 'Tuna', 'Pickles', 'Biscotti', 'Moose', 'Walnut', 'Noodle', 'Yeti', 'Ziggy', 'Captain Fig', 'Crouton', 'Zoë'];
const NAME_CHARS = 14;
/** Letters the neon lettering has, a space, a hyphen, an apostrophe or a full stop. No digits: that ends most ways round the filter. */
const typed = t => t.replace(/[’]/g, "'").replace(/[^A-Za-zÀ-ÖØ-öø-ÿĀ-ſ '.-]/g, '').replace(/^[^A-Za-zÀ-ÿĀ-ſ]+/, '').replace(/([ '.-])[ '.-]+/g, '$1').slice(0, NAME_CHARS);
/** The real filter (rustrict, as the app and the site would use it) is put in when the page is packed. Without it only one word is refused, to draw that state. */
const refused = t => window.nameRefused ? window.nameRefused(t) : /dumbo/i.test(t);
const NO = ['Not in my village.', 'I have heard worse. Still no.', 'No. Think of the children.', 'That stays outside.'];
const RANKS = [[49, 'General'], [46, 'Lieutenant General'], [43, 'Major General'], [40, 'Brigadier General'], [37, 'Colonel'], [34, 'Lieutenant Colonel'], [31, 'Major'], [28, 'Captain'], [25, 'First Lieutenant'], [0, 'Second Lieutenant']];
const MET = [['Dog person, mostly', 'Pack animal'], ['Gave a banana 2 / 10', 'Tough critic'], ['Most themselves at 3 AM', 'Night owl'], ["Grabbed a friend's hand", 'Loyal']];
const SAYS = ['That is the spot.', 'Again. For science.', 'My antennae tingle.'];
const FRIENDS = {
  online: { name: 'Pixel', g: 'violet', pic: 'kit/pc/fox-scarf', happy: 'kit/pc/fox-wave', line: "Sam's grown fox", on: 'Online, playing Igloo 21', badge: 'griffin', lvl: 23, title: 'Level 23', pres: 'Prestige 4', rank: 'Second Lieutenant', days: 104, shells: '70.2 billion', feats: '14/24', cups: ['silver', 'bronze'], lately: 'Listening to One Dance', winter: 3, marks: '14 landmarks' },
  away: { name: 'Comet', g: 'cyan', pic: 'kit/pc/owl-sleep', happy: 'kit/pc/owl-sleep', line: "Kim's young owl", off: 1, badge: 'ice', lvl: 12, title: 'Level 12', rank: 'Staff Sergeant', days: 33, shells: '8.4 million', feats: '5/24', cups: ['bronze'], winter: 1, marks: '3 landmarks' },
  fresh: { name: 'Nugget', g: 'amber', pic: 'kit/pc/penguin-idle', happy: 'kit/pc/penguin-wave', line: "Riley's penguin chick", on: 'Online', badge: 'ice', lvl: 1, title: 'Level 1', rank: 'Private', days: 1 },
  full: { name: 'Thunderbun', g: 'cyan', pic: 'kit/pc/dragon-idle', happy: 'kit/pc/dragon-wave', line: "Alex's elder dragon", on: "Online, playing Hold'em", badge: 'walrus', lvl: 50, title: 'Prestige Master', rank: '160th SOAR, level 7', days: 412, shells: '46.4 trillion', feats: '24/24', cups: ['gold', 'silver', 'bronze'], lately: 'Updated Banada SMP to 2.0.3', tags: ['Richest', 'Highest level'], winter: 12, marks: '48 landmarks' },
};
FRIENDS.long = { ...FRIENDS.full, name: 'Marshmallowing', pic: 'kit/pc/fox-scarf', happy: 'kit/pc/fox-wave', g: 'violet', line: "Maximiliana's hatchling T. rex", on: 'Online, playing Brick by Brick', lvl: 48, title: 'Level 48', pres: 'Prestige 10', rank: 'Lieutenant Commander', badge: 'griffin', days: '1,412', shells: '464.4 quintillion', feats: '24/24', tags: ['Richest', 'Highest level', 'Most things'], lately: 'Updated Northern Lights Shaders to 12.0.31', winter: 112, marks: '148 landmarks' };

function room(p){const c=G[p.g],W=600,H=545,x0=78,x1=522,y0=52,y1=392,dim=p.off?'66':'';let s='';
 for(let r=0;r<=6;r++){const y=y0+(y1-y0)*r/6;s+=`<path d="M${x0} ${y}H${x1}"/>`;if(r<6)for(let i=0;i<7;i++){const x=x0+(x1-x0)*(i+(r%2?.5:0))/6;if(x>x0+4&&x<x1-4)s+=`<path d="M${x} ${y}V${y+(y1-y0)/6}"/>`}}
 for(const [ax,ex] of [[x0,0],[x1,W]])for(let r=1;r<6;r++){const y=y0+(y1-y0)*r/6;s+=`<path d="M${ax} ${y}L${ex} ${H*r/6}"/>`}
 let f='';for(let i=1;i<7;i++){f+=`<path d="M${x0+(x1-x0)*i/7} ${y1}L${W*i/7} ${H}"/>`}for(const t of [.24,.55]){const y=y1+(H-y1)*t,x=x0*(1-t);f+=`<path d="M${x} ${y}H${W-x}"/>`}
 return `<svg width="600" height="560" viewBox="0 0 600 560"><defs><radialGradient id="rg${p.id}" cx=".5" cy=".55" r=".6"><stop offset="0" stop-color="${c}" stop-opacity="${p.off?.06:.2}"/><stop offset="1" stop-color="${c}" stop-opacity="0"/></radialGradient></defs>
 <rect width="600" height="${H}" fill="#0a1130"/><rect x="${x0}" y="${y0}" width="${x1-x0}" height="${y1-y0}" fill="#0b1538"/><path d="M${x0} ${y1}H${x1}L600 ${H}H0Z" fill="#0f1c4b"/><rect width="600" height="${H}" fill="url(#rg${p.id})"/>
 <g fill="none" stroke="#7d90dc" stroke-width="1" opacity=".2">${s}</g><g fill="none" stroke="${c}" stroke-width="1.2" opacity=".28">${f}</g>
 <g fill="none" stroke="${c}${dim}" stroke-width="2.5"><rect x="${x0}" y="${y0}" width="${x1-x0}" height="${y1-y0}"/><path d="M0 0L${x0} ${y0}M600 0L${x1} ${y0}M0 ${H}L${x0} ${y1}M600 ${H}L${x1} ${y1}"/></g><path d="M0 ${H}H600" stroke="${c}" stroke-width="3"/></svg>`}
const PEN = '<svg class="icon" viewBox="0 0 24 24" aria-hidden="true"><path d="M5 19l1-4L16 5l3 3L9 18zM14 7l3 3"/></svg>';
/** The badge of a level. Its number is in the words beside it, so the picture has none. */
const emblem = (k, lvl) => `<img class="emb" src="${artAt(BADGES[k][Object.keys(BADGES[k]).filter(l => lvl >= l).at(-1)])}" alt="">`;
const stands = (pic, cls, act) => { const [w, tall, rel] = BOX[pic], k = (pic.includes('dragon') ? 272 : 310) * rel / tall; return `<img class="bud ${cls}" src="${artAt(pic)}" alt="" data-a="${act}" style="width:${w * k}px;height:${tall * k}px">`; };
/** A little room: the big one again, w by h, with something standing in it. o: act, dark (nothing in it yet), on (chosen), tips. */
function little(w, h, body, o = {}) {
  const d = Math.min(w, h) * .09, y = d * .7, X = w - d, Y = h - d * 1.35, el = o.act ? 'button' : 'div';
  return `<${el} class="cube${o.dark ? ' dark' : ''}${o.on ? ' on' : ''}" style="height:${h}px"${o.act ? ` data-a="${o.act}"` : ''}${o.name ? ` aria-label="${o.name}"` : ''}${attrs(o)}><svg viewBox="0 0 ${w} ${h}" preserveAspectRatio="none"><rect width="${w}" height="${h}" fill="#0a1130"/><path d="M${d} ${Y}H${X}L${w} ${h}H0Z" fill="#0f1c4b"/><rect class="back" x="${d}" y="${y}" width="${X - d}" height="${Y - y}"/><g><rect x="${d}" y="${y}" width="${X - d}" height="${Y - y}"/><path d="M0 0L${d} ${y}M${w} 0L${X} ${y}M0 ${h}L${d} ${Y}M${w} ${h}L${X} ${Y}"/></g></svg>${body}</${el}>`;
}
const number = (n, words, o = {}) => `<div class="fact"><div class="num${o.big ? ' l' : ''}">${n}</div><div class="cp">${words}</div>${o.crown ? `<div class="crown">${o.crown}</div>` : ''}</div>`;
const short = (words, most) => words.length > most ? `<span data-tip="${esc(words)}">${esc(words.slice(0, most - 1).trim())}…</span>` : `<span>${esc(words)}</span>`;
const cost = (s, n) => { let sum = 0, p = s.price; for (let i = 0; i < n; i++) { sum += p; p *= 1.09; } return Math.round(sum); };
const rankAt = l => RANKS.find(([at]) => l >= at)[1];

/** Your own buddy, as a friend's record: the card doesn't care whose it is. */
const mine = s => ({ id: 'own', own: 1, name: s.name, g: 'mint', pic: WORN[s.hat] ?? 'kit/pc/alien-idle', happy: 'kit/pc/alien-happy', badge: 'ice', lvl: s.lvl, title: `Level ${s.lvl}`, rank: rankAt(s.lvl), days: 41, shells: amount(s.purse) });

/** Under the big room. Yours can also show how you met, or the names, in the same place and just as tall. */
function rooms(s, p) {
  if (p.own && s.side === 'met') return `<div class="r1 half">${MET.map(([a, b]) => little(266, 101, `<div class="fact"><b>${a}</b><div class="cp">${b}</div></div>`)).join('')}</div><div class="lk apart"><span class="t-muted">Only you can see this.</span>${link('Back', 'side:', { icon: 'back' })}</div>`;
  if (p.own && s.side === 'names') {
    const no = refused(s.name_box), n = s.name_box.length;
    const box = `<label class="cube namebox${no ? ' no' : ''}" style="height:112px">${little(544, 112, '').replace(/^<div[^>]*>|<\/div>$/g, '')}<input id="name_box" value="${esc(s.name_box)}" maxlength="${NAME_CHARS}" placeholder="A name" aria-label="Name" autocomplete="off" spellcheck="false"><span class="count">${n} / ${NAME_CHARS}</span></label>`;
    const under = no ? `<div class="r2">${little(544, 90, `${art('kit/walrus', 76)}<div class="says">${NO[n % NO.length]}</div>`)}</div>`
      : `<div class="r2 three">${[0, 1, 2].map(i => IDEAS[(s.at + i) % IDEAS.length]).map(w => little(174, 90, `<span class="idea">${w}</span>`, { act: `idea:${w}`, name: w })).join('')}</div>`;
    return `${box}${under}<div class="lk">${link('Never mind', 'side:', { dim: 1 })}</div>`;
  }
  const crown = t => p.tags?.includes(t) ? t : '', [n, word] = (p.shells ?? '').split(' ');
  const level = little(329, 112, `${emblem(p.badge, p.lvl)}<div><div class="lt${p.title.length > 9 ? ' sm' : ''}">${p.title}</div>${p.pres ? `<div class="crown">${p.pres}</div>` : ''}<div class="cp">${p.rank}</div>${crown('Highest level') && !p.pres ? '<div class="crown">Highest level</div>' : ''}</div>`, { act: 'levels', tip: crown('Highest level') ? 'Highest level in the group' : 'All about levels', tipColor: crown('Highest level') ? 'amber' : 'cyan' });
  const rich = p.shells ? number(n, `${word ?? ''} shells`, { big: 1, crown: crown('Richest') }) : number(p.days, p.days === 1 ? 'day together' : 'days together', { big: 1 });
  const top = `<div class="r1">${level}${little(203, 112, rich)}</div>`;
  if (p.own) {
    const hats = HATS.map(([id, pic, name, how]) => { const has = s.have.includes(id), on = s.hat === id; return little(83, 90, `<img class="hat" src="${artAt(pic)}" alt="">`, { act: has ? `hat:${id}` : 'nohat', dark: !has, on, name, tipTitle: name, tip: has ? (on ? 'Wearing it' : 'Put it on') : how, tipColor: has ? 'cyan' : 'muted' }); }).join('');
    return `${top}<div class="r2 six">${hats}</div><div class="lk apart"><span>${p.days} days, 260 h played</span>${link('How we met', 'side:met')}${link(`All about ${s.name}`, 'about')}</div>`;
  }
  const about = `<div class="lk${p.lately ? ' apart' : ''}"><span>${p.line}</span>${p.lately ? short(p.lately, 54 - p.line.length) : ''}</div>`;
  if (!p.shells) return top + about;
  return `${top}<div class="r2 four">${little(148, 90, p.cups ? p.cups.map(c => `<img class="cup" src="${artAt(CUPS[c])}" alt="${c}">`).join('') : number(0, 'trophies'))}${little(104, 90, number(p.winter, p.winter === 1 ? 'winter' : 'winters'), { tipTitle: 'Brick by Brick', tip: p.marks })}${little(104, 90, number(p.days, 'days'))}${little(154, 90, number(p.feats, 'achievements'), { tip: crown('Most things') && 'Most things in the group', tipColor: 'amber' })}</div>${about}`;
}
const named = s => { const n = s.name_box.trim(); return n && n !== s.name && !refused(n) ? n : ''; };
function foot(s, p) {
  const fish = (pic, n, color, name) => key(`<img class="fish" src="${artAt(pic)}" alt="">${n}`, `send:${n}`, { color, off: s.sent[p.id], tipTitle: name, tip: s.sent[p.id] ? 'Not again until tomorrow' : 'Three treats left this week', tipColor: color });
  if (!p.own) return go(s.sent[p.id] ? 'Sent' : `Send ${s.name} over`, 'send:0', { off: s.sent[p.id] }) + fish('sardine', 15, 'cyan', 'Bring a sardine') + fish('salmon', 60, 'pink', 'Bring a salmon');
  if (s.side === 'names') return go(`Call it ${refused(s.name_box) || !s.name_box.trim() ? 'that' : esc(s.name_box.trim())}`, 'call', { off: !named(s) }) + key('Shuffle', 'shuffle', { color: 'violet' });
  if (s.lvl >= 50) return `<div class="grand">${[...Array(12)].map((_, i) => `<i style="left:${5 + i * 8.2}%;animation-delay:${-(i * 7 % 12) * .23}s;--d:${(i % 3 - 1) * 14}px"></i>`).join('')}${go('Prestige', 'prestige')}<svg class="run" aria-hidden="true"><rect pathLength="100"/></svg></div>`;
  const ten = Math.min(10, 50 - s.lvl), sum = cost(s, ten);
  if (s.asking) return go(`Buy ${ten} ${price(sum)}`, 'buy') + key('Not now', 'calm', { color: 'amber' });
  return go(`Level up ${price(s.price)}`, 'up', { off: s.purse < s.price }) + (ten > 1 ? key(`Buy ${ten}`, 'many', { color: 'amber', off: s.purse < sum, tip: `${amount(sum)} shells` }) : '');
}
// Asleep: three neon Zs drift up from its head, one after the other.
const ZS = `<div class="zs" aria-hidden="true">${[0, 1, 2].map(i => `<svg viewBox="0 0 24 24" style="--i:${i}"><path d="M4 4H20L4 20H20"/></svg>`).join('')}</div>`;
const BURST = `<div class="burst" aria-hidden="true">${[...Array(26)].map((_, i) => { const a = i / 26 * Math.PI * 2, r = 190 + i % 3 * 55; return `<i style="--x:${(Math.cos(a) * r).toFixed()}px;--y:${(Math.sin(a) * r).toFixed()}px;background:var(--${['amber', 'coral', 'pink', 'cyan', 'mint'][i % 5]})"></i>`; }).join('')}</div>`;
function playerCard(s, p) {
  const name = p.own && s.side === 'names' && s.name_box.trim() && !refused(s.name_box) ? esc(s.name_box) : p.name;
  const line = p.own ? (s.said ? `<div class="who t-mint">${s.said}</div>` : '') : `<div class="who ${p.off ? 't-muted' : 't-mint'}"><i class="dot"></i>${p.off ? 'Not online right now' : p.on}</div>`;
  return `<div class="pc b${p.own && s.lvl >= 50 ? ' peak' : ''}" style="--g:${G[p.g]}${p.off ? '99' : ''}">${room(p)}<div class="nm">${name}</div><div class="say">${line}</div>
    ${p.own ? `<button class="corner left" data-a="side:names" aria-label="Change name" data-tip="Change name">${PEN}</button><div class="side" style="left:26px">${key('Pet', 'pet', { color: 'mint' })}</div><div class="side" style="right:26px">${key(s.quiet ? 'Talk' : 'Shh', 'hush', { color: 'violet', tip: s.quiet ? `Let ${s.name} talk again` : `${s.name} only speaks up when it matters` })}</div>` : ''}
    <div class="floor">${stands(s.happy ? p.happy : p.pic, s.happy ? 'hop' : 'breathe', p.own ? 'pet' : 'wave')}${p.off ? ZS : ''}</div>${s.burst ? BURST : ''}<button class="corner right" data-a="shut" aria-label="Close">${icon('close')}</button>
    <div class="low">${rooms(s, p)}</div><div class="ft kr">${foot(s, p)}</div></div>`;
}
let calm;
function cheer(s, words) { s.happy = true; s.said = words; clearTimeout(calm); calm = setTimeout(() => { s.happy = false; s.said = ''; paint(); }, 1500); }

PAGE({
  id: 'player-card', place: 'home', title: 'Player card', buddyAway: true,
  shows: [['own', 'Yours'], ['online', 'Friend online'], ['away', 'Friend away'], ['fresh', 'Brand new'], ['full', 'Has everything'], ['met', 'How we met'], ['names', 'New name'], ['refused', 'Name refused'], ['poor', 'Too few shells'], ['ask', 'Most of your shells'], ['top', 'Level 50'], ['long', 'Longest words']],
  state: show => ({ who: FRIENDS[show] ? show : 'own', name: 'Waffles', at: 0, lvl: show === 'top' ? 50 : 23, price: 112051, purse: show === 'poor' ? 84210 : show === 'ask' ? 2100000 : 2609417330, asking: show === 'ask', side: { met: 'met', names: 'names', refused: 'names' }[show] ?? '', name_box: show === 'refused' ? 'Dumbo' : 'Waffles', have: ['toque', 'scarf', 'lantern', 'chef_hat'], hat: '', quiet: false, sent: {}, said: '', happy: false, pets: 0 }),
  draw(s, { narrow }) {
    const five = [['own', mine(s)], ...['online', 'away', 'fresh', 'full'].map(k => [k, FRIENDS[k]])];
    return page('', '', `<div class="crowd">${five.map(([k, p]) => { const [w, h, rel] = BOX[p.pic], t = (narrow ? 150 : 230) * rel; return `<button data-a="open:${k}"><img src="${artAt(p.pic)}" alt="" style="height:${t}px;width:${w * t / h}px"><span class="name">${p.name}</span></button>`; }).join('')}</div>`);
  },
  over(s, w, h) {
    if (!s.who) return '';
    const p = s.who === 'own' ? mine(s) : { id: s.who, ...FRIENDS[s.who] }, k = Math.min((h - 36 - Math.max(16, h * .05 - 20)) / 934, (w - 40) / 600, 1.3);
    return `<div class="veil" style="inset:auto;left:0;top:36px;width:${w / k}px;height:${(h - 36) / k}px;transform:scale(${k});padding:0">${playerCard(s, p)}</div>`;
  },
  on: {
    open(s, who) { s.who = who; s.side = ''; if (who !== 'away') cheer(s, ''); }, shut(s) { s.who = ''; s.side = ''; s.asking = false; },
    side(s, what) { s.side = what ?? ''; s.name_box = s.name; if (what === 'names') setTimeout(() => { $('name_box')?.focus(); $('name_box')?.select(); }, 90); },
    idea(s, w) { s.name_box = w; }, shuffle(s) { s.at = (s.at + 3) % IDEAS.length; },
    call(s) { s.name = named(s) || s.name; s.side = ''; cheer(s, ''); },
    hat(s, id) { s.hat = s.hat === id ? '' : id; }, nohat() {},
    pet(s) { cheer(s, s.quiet ? '' : SAYS[s.pets++ % SAYS.length]); }, wave(s) { if (s.who !== 'away') cheer(s, ''); },
    hush(s) { s.quiet = !s.quiet; },
    up(s) { s.purse -= s.price; s.price = Math.round(s.price * 1.09); s.lvl++; cheer(s, ''); },
    many(s) { const sum = cost(s, Math.min(10, 50 - s.lvl)); if (sum > s.purse / 2) s.asking = true; else P.on.buy(s); },
    buy(s) { const n = Math.min(10, 50 - s.lvl); s.purse -= cost(s, n); s.price = Math.round(s.price * 1.09 ** n); s.lvl += n; s.asking = false; cheer(s, ''); },
    calm(s) { s.asking = false; },
    send(s) { s.sent[s.who] = true; },
    about(s) { say(`${s.name}'s page opens here.`); }, levels() { say('The Levels page opens here.'); }, prestige(s) { s.burst = true; cheer(s, ''); setTimeout(() => { s.burst = false; say('Then the Levels page opens, as it does now.'); paint(); }, 1500); }, away() { say('Only the card works in this drawing.'); },
  },
});
// What can't be written in neon never lands in the box. Enter calls it that.
document.addEventListener('input', e => { if (e.target.id === 'name_box') { const t = typed(e.target.value); if (t !== e.target.value) { const at = e.target.selectionStart - (e.target.value.length - t.length); e.target.value = t; e.target.setSelectionRange(at, at); } } }, true);
document.addEventListener('keydown', e => { if (e.target.id === 'name_box' && e.key === 'Enter' && named(state)) { P.on.call(state); paint(); } });
