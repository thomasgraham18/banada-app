// The buddy's page: Today and Collection, refined. The card in the middle is the approved player card, as a picture.
const DO = [
  ['Turned up', 'Done', 'icon-open', 10, 1], ['Get an update', 'Wins a prize', 'icon-updates', 4], ['Play a pack', '10 min', 'sign-minecraft', 4], ['Play an hour', 'Any game', 'icon-hours', 3],
  ['Buddy game', '3 min', 'holdem', 3], ['Win a hand', 'Igloo 21', 'igloo-21', 3], ['Go visiting', 'A friend', 'icon-help', 1]];
const FEATS = [
  ['Unpacked', 'First pack installed', 'feat-unpacked', 1], ['Regular', 'Banada on 7 days', 'feat-regular', 1], ['Marathon', 'Played for 10 hours', 'feat-marathon', 1], ['Ice legs', '1,000 m in Snow Run', 'feat-ice-legs', 1], ['Gone fishing', 'Caught 100 fish', 'feat-gone-fishing', 1],
  ['Parcel service', '10 updates or packs', 'feat-parcel-service', .9, '9 of 10'], ['Open door', '5 friends\' buddies over', 'feat-open-door', .8, '4 of 5'], ['Full wardrobe', 'Earned four hats', 'feat-wardrobe', .5, '2 of 4'],
  ['Part of the furniture', 'Banada on 100 days', 'feat-furniture', .44, '44 of 100'], ['Out visiting', 'Visited 5 friends', 'feat-out-visiting', .2, '1 of 5'], ['Full igloo', 'Played with three friends', 'feat-full-igloo', 0], ['Night watch', 'Here with the server off', 'feat-night-watch', 0],
  ['Dealt in', 'Finished a Hold\'em game', 'feat-dealt-in', 0], ['Card shark', 'Beat three friends', 'feat-card-shark', 0], ['Stone face', 'Won a pot with nothing', 'feat-stone-face', 0], ['Northern lights', 'A straight flush', 'feat-northern-lights', 0]];
const HATS = [['toque', 'Toque', 'hat-toque', 'Install a pack'], ['scarf', 'Scarf', 'hat-scarf', 'Play with three friends'], ['goggles', 'Goggles', 'hat-goggles', 'Slide 1,000 m'], ['lantern', 'Lantern', 'hat-lantern', 'Come by when the server is off'], ['chef', 'Chef hat', 'hat-chef', 'Have 5 friends over', '4 of 5'], ['explorer', 'Explorer cap', 'hat-explorer', 'Visit 5 friends', '1 of 5'], ['visor', 'Visor', 'hat-visor', 'Beat 3 friends at Hold\'em']];
const CUPS = [['Igloo Hold\'em', 'Won the last one', 'trophy-cup-gold'], ['Night Crown', 'Last Game Night', 'keep-crown'], ['Lucky Tusk', 'Last Hold\'em game', 'keep-tusk'], ['Kings of the Ice', 'First win', 'trophy-chess-bronze'], ['Plinko', '10 wins', 'trophy-plinko-silver']];
const KEPT = [['Founding friend', 'Winter 2026', 'keep-founding'], ['The First Winter', 'Open it again', 'keep-year'], ['Mr. Walrus\'s ledger', '1 Dec 2026', 'keep-ledger'], ['First snowball', '20 Nov 2026', 'keep-snowballs'], ['Stargazer', '4 Dec 2026', 'keep-spyglass'], ['Winter 2', 'With Sam and Kim', 'keep-globe']];
const DOOR = [['Pebble', 'Kim\'s penguin brought 5 shells', 'kit/b-kim', 'Today'], ['Moss', 'Riley\'s buddy came to play', 'kit/b-riley', 'Tuesday'], ['Tofu', 'Sam\'s buddy left a snowball', 'kit/b-sam', 'Dec 20']];
const TABS = [['today', 'Today'], ['story', 'Story'], ['things', 'Collection'], ['about', 'About']];

const stand = (list, tall, cls = '') => `<div class="stand ${cls}" style="--tall:${tall}px;--n:${list.length}">${list.join('')}</div>`;
const thing = (name, small, picture, o = {}) => `<${o.act ? 'button' : 'div'} class="thing ${o.cls ?? ''}"${o.act ? ` data-a="${o.act}"` : ''}${attrs(o)}>${art(picture)}<span class="name">${name}</span><small>${small}</small>${o.more ?? ''}</${o.act ? 'button' : 'div'}>`;
const topbar = (narrow, fresh) => [`<nav class="places">${[['Brick by Brick', 'icon-bricks'], ['Games', 'icon-games'], ['Pantry', 'icon-pantry'], ['Snow Market', 'icon-market']].map(([w, p]) => `<button data-a="away" aria-label="${w}">${art(p)}${narrow ? '' : w}</button>`).join('')}</nav>`, `<span class="fish">${(fresh ? [['sardine', 0], ['salmon', 0], ['jelly', 0]] : [['sardine', 4], ['salmon', 1], ['jelly', 2]]).map(([p, n]) => `<span>${art(p)}${n}</span>`).join('')}</span>${purse(fresh ? 100 : 46400000)}`];

function doing(s) {
  return stand(DO.map(([name, small, p, n, done], i) => {
    const did = done || s.did.has(i), best = !did && i === s.best;
    return thing(name, did ? '<span class="t-mint">Done</span>' : small, p, { act: did ? '' : `did:${i}`, cls: `do${did ? ' did' : ''}${best ? ' best' : ''}`, more: `<b class="plus">+${n}</b>` });
  }), 66, 'doing');
}
const points = s => 10 + Math.min(10, DO.reduce((n, d, i) => n + (s.did.has(i) ? d[3] : 0), 0));
const WORDS = ['No', 'One', 'Two', 'Three', 'Four', 'Five', 'Six', 'Seven', 'Eight', 'Nine', 'Ten'];
function slots(s) {
  const got = points(s) - 10, soon = s.best < 0 ? 0 : DO[s.best][3];
  return `<div class="slots" data-tip="Each thing counts once a day. Miss a day and nothing is lost."><i class="on first"></i>${Array.from({ length: 10 }, (_, i) => `<i class="${i < got ? 'on' : i < got + soon ? 'soon' : ''}"></i>`).join('')}</div>`;
}
const near = s => `<div class="near">${(s.fresh ? [FEATS[1]] : [FEATS[5], FEATS[6], FEATS[7]]).map(f => s.fresh ? ['Regular', 'Six more days to go', 'feat-regular', .14, '1 of 7'] : [f[0], { 5: 'One more to go', 6: 'One more to go', 7: 'Two more to go' }[FEATS.indexOf(f)], f[2], f[3], f[4]]).map(([n, w, p, k, of]) => `<div>${art(p)}<span class="name" data-tip="${of}">${n}</span>${bar(k)}<small>${w}</small></div>`).join('')}</div>`;
const won = s => s.fresh ? '<p class="t-muted">Your first trophy will stand here.</p>' : stand([...CUPS.slice(0, 2), ...FEATS.slice(0, 3)].map(([n, w, p]) => `<div class="thing" data-tip="${esc(n)}: ${esc(w)}">${art(p)}</div>`), 74, 'won');
const door = s => s.fresh ? '<p>Nobody has been over yet.</p>' + acts(quiet('Go visiting', 'away')) : DOOR.map(([n, w, p, d]) => row(p, n, w, `<span class="mono t-muted">${d}</span>`)).join('');

function today(s, { narrow, w, h, vast }) {
  const title = `<div class="count"><h1 class="script">${points(s) >= 20 ? 'All done today' : `${WORDS[20 - points(s)]} to go today`}</h1><span class="big">${points(s)}<span class="t-muted"> / 20</span></span></div>${slots(s)}`;
  const ages = s.fresh ? '<p class="t-muted">This is where it starts.</p>' : `<div class="age">${art('kit/age-1')}<b></b><span class="name">Kit</span><small>Day 1</small></div><div class="age">${art('kit/age-2')}<b></b><span class="name">Young fox</span><small>First hat</small></div>`;
  const ahead = `<div class="age next" data-tip="Something small, later.">${art('keep-globe', 0, 'dark')}<em>?</em><b></b><span class="name t-amber">${s.fresh ? 'In 59 days' : 'In 16 days'}</span><small>A surprise</small></div><div class="age next">${s.fresh ? art('kit/age-ice2') : art('kit/age-ice')}<b></b><span class="name">${s.fresh ? 'Young fox' : 'Elder fox'}</span><small class="t-amber">${s.fresh ? '50 points to go' : 'In 136 days'}</small></div>`;
  if (narrow) return `<img class="lying" src="${artAt('kit/card-lying')}" alt="Biscuit's card">
    <div>${title}${doing(s)}</div>${section('Nearly yours', near(s))}
    ${section(s.fresh ? 'The walk to young fox' : 'The walk to elder', `<div class="walk flat">${ages}${ahead}</div>`)}
    <div class="pair">${section('Won so far', won(s), s.fresh ? '' : '<span class="lab c-amber">5 of 16</span>')}${section('Came to the door', door(s))}</div>`;
  const tall = h - 176, cw = Math.min(tall * 451 / 932, vast ? 520 : 540), ch = cw * 932 / 451, ground = Math.min(ch * .555, 540);
  return `<div class="day${w - cw < 1100 ? ' tight' : ''}" style="--card:${cw}px;--ch:${ch}px;--ground:${ground}px;--left:${vast ? 540 : 380}px"><div class="line"></div>
    <div class="side"><div class="up">${section('Won so far', won(s), s.fresh ? '' : '<span class="lab c-amber">5 of 16</span>')}</div><div class="walk">${ages}</div><div class="down">${section('Came to the door', door(s))}</div></div>
    <img class="tallcard" src="${s.fresh ? artAt('kit/card-kit') : artAt('kit/card-tall')}" alt="Biscuit's card">
    <div class="side"><div class="up">${title}${doing(s)}</div><div class="walk ahead">${ahead}</div><div class="down">${section('Nearly yours', near(s))}</div></div></div>`;
}

function things(s, { narrow, vast }) {
  const cups = s.fresh ? [] : CUPS, kept = s.fresh ? KEPT.slice(0, 1) : KEPT;
  const shelves = `<div class="shelves" style="--a:${Math.max(cups.length, 4)};--b:${Math.max(kept.length, 4)}">${section('Trophies', cups.length ? stand(cups.map(c => thing(...c)), 96, 'gold') : '<p class="t-muted">Win a game with friends and it stands here.</p>')}${section('Keepsakes', stand(kept.map((c, i) => thing(...c, i === 1 ? { act: 'away' } : {})), 96, 'violet'))}</div>`;
  const hats = section('Hats', stand(HATS.map(([id, n, p, how, of]) => {
    const has = !s.fresh && (id === 'toque' || id === 'goggles'), on = has && s.hat === id;
    return thing(n, on ? '<span class="t-mint">Wearing it</span>' : has ? '<span class="t-cyan">Put it on</span>' : how + (of && !s.fresh ? ` <span class="t-amber">${of}</span>` : ''), p, { act: has ? `hat:${id}` : '', cls: `hat${on ? ' on' : ''}${has ? '' : ' shape'}` });
  }), 88), `<span class="lab c-muted">${s.fresh ? 0 : 2} of 7</span>`);
  const all = s.fresh ? FEATS.map((f, i) => i === 1 ? [f[0], f[1], f[2], .14, '1 of 7'] : [f[0], f[1], f[2], 0]) .sort((a, b) => b[3] - a[3]) : FEATS;
  const feats = section('Achievements', `<div class="feats">${all.map(([n, w, p, k, of]) => thing(n, w, p, { cls: `feat ${k === 1 ? 'has' : k ? 'begun' : 'dark'}`, tip: of, more: k && k < 1 ? bar(k) : '' })).join('')}</div>`, `<span class="lab c-amber">${s.fresh ? 0 : 5} of 16 won</span>`);
  return shelves + hats + feats;
}

// Every item with the picture it has now on the left and the new one on the right.
const PAIRS = [
  ['Unpacked', 'kit/old-unpacked', 'feat-unpacked'], ['Regular', 'kit/old-regular', 'feat-regular'], ['Marathon', 'kit/old-marathon', 'feat-marathon'], ['Ice legs', 'kit/old-ice-legs', 'feat-ice-legs'], ['Gone fishing', 'kit/old-gone-fishing', 'feat-gone-fishing'], ['Parcel service', 'kit/old-parcel-service', 'feat-parcel-service'],
  ['Open door', 'kit/old-open-door', 'feat-open-door'], ['Full wardrobe', 'kit/old-wardrobe', 'feat-wardrobe'], ['Part of the furniture', 'kit/old-furniture', 'feat-furniture'], ['Out visiting', 'kit/old-out-visiting', 'feat-out-visiting'], ['Full igloo', 'kit/old-full-igloo', 'feat-full-igloo'], ['Night watch', 'kit/old-night-watch', 'feat-night-watch'],
  ['Dealt in', 'kit/old-dealt-in', 'feat-dealt-in'], ['Card shark', 'kit/old-card-shark', 'feat-card-shark'], ['Stone face', 'kit/old-stone-face', 'feat-stone-face'], ['Northern lights', 'kit/old-northern-lights', 'feat-northern-lights'], ['Handy', 'kit/old-handy', 'feat-handy'], ['Avalanche', 'kit/old-avalanche', 'feat-avalanche'],
  ['Weather report', 'kit/old-weather-report', 'feat-weather-report'], ['Clear skies', 'kit/old-clear-skies', 'feat-clear-skies'], ['Dug out', 'kit/old-dug-out', 'feat-dug-out'], ['Lookout', 'kit/old-lookout', 'feat-lookout'], ['Mended net', 'kit/old-mended-net', 'feat-mended-net'], ['Calm winter', 'kit/old-calm-winter', 'feat-calm-winter']];
const KEPT_PAIRS = [['Founding friend', 'kit/old-founding', 'keep-founding'], ['The First Winter', 'kit/old-year', 'keep-year'], ['Mr. Walrus\'s ledger', 'kit/old-ledger', 'keep-ledger'], ['Snow globe', 'kit/old-globe', 'keep-globe'], ['First snowball', 'kit/old-snowballs', 'keep-snowballs'], ['Stargazer', 'kit/old-spyglass', 'keep-spyglass']];
const pairs = list => `<div class="pairs">${list.map(([n, a, b]) => `<div>${art(a)}${art(b)}<span class="name">${n}</span></div>`).join('')}</div>`;

PAGE({
  id: 'buddy', place: 'buddy', title: 'Biscuit', buddyAway: true,
  shows: [['today', 'Today'], ['collection', 'Collection'], ['newtoday', 'Today, brand new friend'], ['newcollection', 'Collection, brand new friend'], ['beside', 'Old and new items'], ['beforetoday', 'Today as it is now'], ['beforecollection', 'Collection as it is now']],
  state: show => ({ tab: /collection/.test(show) ? 'things' : 'today', fresh: /^new/.test(show), hat: 'toque', best: 1, did: new Set() }),
  over: () => view.show === 'beforetoday' ? `<img class="before" src="${artAt('kit/before-today')}" alt="Today as it is now">` : view.show === 'beforecollection' ? `<img class="before" src="${artAt('kit/before-coll')}" alt="Collection as it is now">` : '',
  draw(s, shape) {
    if (view.show === 'beside') return `<div class="page">${title('Old and new')}${section('Achievements', pairs(PAIRS), '<span class="lab c-muted">Now on the left, new on the right</span>')}${section('Keepsakes', pairs(KEPT_PAIRS))}</div>`;
    const t = topbar(shape.narrow, s.fresh), body = s.tab === 'things' ? things(s, shape) : today(s, shape);
    return page(...t, `<div class="body ${s.tab}">${choice(TABS, s.tab, 'tab')}${body}</div>`);
  },
  on: {
    tab(s, t) { if (t === 'story' || t === 'about') say('This tab stays as it is.'); else s.tab = t; },
    hat(s, id) { s.hat = s.hat === id ? '' : id; },
    did(s, i) { s.did.add(+i); s.best = points(s) >= 20 ? -1 : DO.findIndex((d, n) => !d[4] && !s.did.has(n)); },
    away() { say('That opens another page.'); },
  },
});
