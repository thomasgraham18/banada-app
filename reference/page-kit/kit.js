// The pieces a page is made of, each named after its twin in ui/src/pieces.rs where there is one.
// `act` is what a press does: "name:argument", answered by the page's on.name(state, argument).
const esc = t => String(t).replace(/[&<>"']/g, c => `&#${c.charCodeAt(0)};`);
const ART = window.ART ?? {}; // filled by pack.py
/** A picture: one of assets/places by its name, art('shell'), or a whole buddy from art/ here, art('kit/fox'). */
const art = (path, height, cls = '') => `<img src="${artAt(path)}" alt="" class="${cls}"${height ? ` style="height:${height}px"` : ''}>`;
/** Only its address, for a picture that a page places itself. */
const artAt = path => { const p = path.includes('/') ? path : `places/${path}`; return ART[p] ?? (p.startsWith('kit/') ? `${p.replace('kit/', 'art/')}.webp` : `../../assets/${p}.png`); };
const ICONS = {
  find: 'M10 4a6 6 0 1 0 .01 0M15 15l5 5', folder: 'M3 7h6l2 2h10v10H3zM3 7V5h6', again: 'M20 11a8 8 0 0 0-14-4L4 9M4 4v5h5M4 13a8 8 0 0 0 14 4l2-2M20 20v-5h-5',
  back: 'M15 5l-7 7 7 7', next: 'M9 5l7 7-7 7', down: 'M5 9l7 7 7-7', close: 'M6 6l12 12M18 6L6 18', out: 'M9 5H5v14h14v-4M13 5h6v6M19 5l-9 9', copy: 'M8 8h11v12H8zM5 16V4h11', plus: 'M12 5v14M5 12h14',
};
const icon = n => `<svg class="icon" viewBox="0 0 24 24" aria-hidden="true"><path d="${ICONS[n]}"/></svg>`;
const attrs = ({ off, tip, tipTitle, tipColor } = {}) => `${off ? ' disabled' : ''}${tip ? ` data-tip="${esc(tip)}"` : ''}${tipTitle ? ` data-tip-title="${esc(tipTitle)}"` : ''}${tipColor ? ` data-tip-color="${tipColor}"` : ''}`;

// What you press.
/** The one main button of the page. */
const go = (words, act, o) => `<button class="go" data-a="${act}"${attrs(o)}>${words}</button>`;
/** A key. o: color, small, lit (it has just become possible), minor (only tidies up), letter (its keyboard key), off, tip. */
const key = (words, act, o = {}) => `<button class="key c-${o.color ?? 'cyan'}${o.small ? ' small' : ''}${o.lit ? ' lit' : ''}${o.minor ? ' minor' : ''}" data-a="${act}"${attrs(o)}>${o.letter ? `<kbd class="kbd">${o.letter}</kbd>` : ''}${words}${o.lit ? '<svg class="run" aria-hidden="true"><rect pathLength="100"/></svg>' : ''}</button>`;
/** A thin box: going somewhere else, tools, anything that must not call for attention. o: icon. */
const quiet = (words, act, o = {}) => `<button class="quiet" data-a="${act}"${attrs(o)}>${o.icon ? icon(o.icon) : ''}${words}</button>`;
const link = (words, act, o = {}) => `<button class="link${o.dim ? ' dim' : ''}" data-a="${act}"${attrs(o)}>${o.icon ? icon(o.icon) : ''}${words}</button>`;
const acts = (body, mid) => `<div class="acts${mid ? ' mid' : ''}">${body}</div>`;

// Choosing.
/** The bar of places. list: [id, words, picture]. */
const places = (list, on, act) => `<nav class="places">${list.map(([id, w, p]) => `<button class="${id === on ? 'on' : ''}" data-a="${act}:${id}">${art(p)}${w}</button>`).join('')}</nav>`;
/** Two to four short words, one of them chosen. list: [id, words]. */
const choice = (list, on, act) => `<div class="choice">${list.map(([id, w]) => `<button class="${String(id) === String(on) ? 'on' : ''}" aria-pressed="${String(id) === String(on)}" data-a="${act}:${id}">${w}</button>`).join('')}</div>`;
/** A thing to pick, with a picture. up: the picture stands over the name, for a shelf of things. dim: there, but not now. */
const pick = (picture, name, small, act, o = {}) => `<button class="pick${o.on ? ' on' : ''}${o.up ? ' up' : ''}${o.dim ? ' dim' : ''}" aria-pressed="${!!o.on}" data-a="${act}"${attrs(o)}>${art(picture)}<span><span class="name">${name}</span>${small ? `<small>${small}</small>` : ''}</span></button>`;
/** each: the least width of a thing, tall: the height of its picture. Fewer things, larger numbers. */
const shelf = (body, each = 170, tall = 112) => `<div class="shelfrow" style="--each:${each}px;--tall:${tall}px">${body}</div>`;
const tick = (words, act, on) => `<button class="tick${on ? ' on' : ''}" role="checkbox" aria-checked="${!!on}" data-a="${act}"><i></i><span>${words}</span></button>`;
const toggle = (name, small, act, on, o) => `<button class="row${on ? ' on' : ''}" role="switch" aria-checked="${!!on}" data-a="${act}"${attrs(o)}><span class="grow"><span class="name">${name}</span>${small ? `<small>${small}</small>` : ''}</span><i class="sw"></i></button>`;
/** A search or a line of text. Its value lands in state[id]. */
const field = (id, hint, value = '', o = {}) => `<label class="field">${o.icon ? icon(o.icon) : ''}<input id="${id}" value="${esc(value)}" placeholder="${hint}" aria-label="${hint}" autocomplete="off" spellcheck="false"></label>`;

// Showing.
const title = words => `<h1 class="script">${words}</h1>`;
const label = (words, color) => `<h3 class="lab${color ? ` c-${color}` : ''}">${words}</h3>`;
/** A part of a page: a small cyan label, what goes at its right, and the body. */
const section = (words, body, right = '') => `<section><div class="head">${label(words)}${right}</div>${body}</section>`;
const row = (picture, name, small = '', right = '') => `<div class="row">${picture ? art(picture) : ''}<div class="grow"><span class="name">${name}</span>${small ? `<small>${small}</small>` : ''}</div>${right}</div>`;
const stat = (words, number, o = {}) => `<div class="stat${o.mid ? ' mid' : ''}">${label(words)}<span class="${o.huge ? 'huge' : 'big'}${o.color ? ` c-${o.color}` : ''}">${number}</span></div>`;
const tag = (words, color) => `<span class="tag${color ? ` c-${color}` : ''}">${words}</span>`;
const bar = (part, color = 'cyan') => `<div class="bar c-${color}"><i style="width:${Math.max(2, part * 100)}%"></i></div>`;
/** The one glowing card of the page. */
const card = (body, color = 'cyan') => `<section class="card c-${color}">${body}</section>`;
const box = body => `<div class="box">${body}</div>`;
/** Nothing here yet: a picture, a short line, and what to do about it. */
const nothing = (picture, name, words, more = '') => `<div class="none">${art(picture, 0, 'bob')}<h2 class="h2">${name}</h2><p>${words}</p>${more}</div>`;
/** Your own shells: every digit, always at the top right. */
const purse = shells => `<div class="purse">${label('Your shells')}<div>${art('shell')}${shells.toLocaleString('en-US')}</div></div>`;
/** Any other amount of shells: 1.2 million, 46.4 billion. The app's own words for more are in core/src/format.rs. */
const amount = n => { for (const [size, word] of [[1e18, 'quintillion'], [1e15, 'quadrillion'], [1e12, 'trillion'], [1e9, 'billion'], [1e6, 'million']]) if (n >= size) return `${+(n / size).toFixed(1)} ${word}`; return n.toLocaleString('en-US'); };

/** An amount with its shell, for a shelf or a button. */
const price = n => `<span class="price">${art('shell')}${amount(n)}</span>`;

// The page.
const page = (left, right, body) => `<div class="page"><header class="top">${left}<span class="push"></span>${right}</header>${body}</div>`;
/** Columns, as CSS tracks for the usual, the vast (21:9) and the narrow window. */
const columns = (list, usual, o = {}) => `<div class="cols" style="--cols:${usual};--vast:${o.vast ?? usual}${o.narrow ? `;--narrow:${o.narrow}` : ''}">${list.join('')}</div>`;
/** cls: middle (centred in its room), wide (whole width when narrow), first (on top when narrow). */
const column = (body, cls = '') => `<div class="col ${cls}">${body}</div>`;
/** A question over the page. Only for something that can't be undone or that costs. */
const question = (words, more, buttons, color) => card(`<h2 class="h2">${words}</h2>${more ? `<p>${more}</p>` : ''}${acts(buttons, true)}`, color).replace('class="card', 'class="card ask');
