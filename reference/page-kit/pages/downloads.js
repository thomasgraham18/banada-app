// The example: Files > Downloads. Copy this file for a new page and change the last script in index.html.
const PACKS = [
  { id: 'shaders', name: 'Banada shader pack', art: 'snow-globe', size: '115 MB', fresh: 'New version', about: 'Shaders and light settings for the server.', files: [['Northern Lights v3', '84 MB'], ['Northern Lights v3 lite', '31 MB'], ['Read me first', '10 KB']] },
  { id: 'worlds', name: 'Our old worlds', art: 'snow-fort', size: '6.7 GB', about: 'Every world from before the big move.', files: [['Igloo Island', '1.2 GB'], ['The Long Winter', '2.3 GB'], ['Sky Harbour', '3.1 GB']] },
  { id: 'walls', name: 'Wallpapers', art: 'paper-star', size: '33 MB', about: 'The village at night, in every size.', files: [['Village', '6 MB'], ['Village, ultrawide', '11 MB'], ['Aurora, ultrawide', '12 MB']] },
];
PAGE({
  id: 'downloads', place: 'files', title: 'Downloads', roomy: true,
  shows: [['usual', 'Something to get'], ['done', 'Just downloaded'], ['none', 'Nothing yet']],
  state: show => ({ pack: 'shaders', off: {}, done: show === 'done', none: show === 'none', past: [['Wallpapers', 'December 20'], ['Banada shader pack 1.3', 'December 12'], ['Server rules', 'November 30']] }),
  draw(s, { narrow }) {
    const top = [places([['downloads', 'Downloads', 'place-depot'], ['send', 'Send files', 'sled']], 'downloads', 'away'), quiet('Change folder', 'folder', { icon: 'folder' })];
    const past = section('Downloaded before', s.past.map(([name, day]) => row('', name, day, link('Show', 'shown', { icon: 'folder' }))).join(''));
    if (s.none) return page(...top, columns([column(nothing('place-depot', 'Nothing to download yet', 'When Thomas puts files up, they show here.'), 'middle')], 'minmax(0,1fr)', { narrow: 'minmax(0,1fr)' }));
    const p = PACKS.find(x => x.id === s.pack), left = p.files.filter(([f]) => !s.off[f]).length;
    const list = section('From Thomas', PACKS.map(x => pick(x.art, x.name, x.fresh && !s.done ? `<span class="t-amber">${x.fresh}</span>` : x.size, `pack:${x.id}`, { on: x.id === p.id })).join(''));
    const subject = card(`<div style="display:grid;gap:9px;justify-items:center;text-align:center">${art(p.art, narrow ? 112 : 190)}<h2 class="h2" style="margin-top:8px">${p.name}</h2><p>${p.about}</p>${s.done ? '<span class="mono t-mint">Saved</span>' : `<span class="mono t-muted">${left === p.files.length ? p.size : `${left} of ${p.files.length}`}</span>`}</div>
      <div>${p.files.map(([f, size]) => `<div class="row" style="min-height:56px;padding:8px 0!important"><span class="grow">${tick(f, `file:${f}`, !s.off[f])}</span><span class="mono t-muted">${size}</span></div>`).join('')}</div>
      ${acts(s.done ? key('Open', 'shown', { color: 'mint', lit: true }) : go('Download', 'get', { off: !left }), true)}`);
    return page(...top, columns([column(list), column(subject), column(past, 'wide')], '340px minmax(0,1.2fr) minmax(0,.9fr)', { vast: '460px minmax(0,1.1fr) minmax(0,.9fr)', narrow: '290px minmax(0,1fr)' }));
  },
  on: {
    pack(s, id) { s.pack = id; s.done = false; s.off = {}; },
    file(s, f) { s.off[f] = !s.off[f]; s.done = false; },
    get(s) { s.done = true; },
    folder() { say('The folder picker opens here.'); },
    shown() { say('The folder is open.'); },
  },
});
