// The window round a drawing: its size and zoom, the signpost, tips, questions and what a press does.
// A page calls PAGE({...}) once. ?plain fills the browser window with the drawing alone (check.js, screenshots).
const WINDOWS = { small: [960, 660], laptop: [1366, 768], hd: [1920, 1080], tall: [1720, 1300], wide: [3440, 1440] };
const SIGNS = [['home', 'Home', 'igloo-awake', 'cyan'], ['buddy', 'Biscuit', 'kit/head', 'mint'], ['games', 'Games', 'igloo-21', 'pink'], ['minecraft', 'Minecraft', 'sign-minecraft', 'mint', 1], ['mods', 'Mods', 'sign-mods', 'amber'], ['files', 'Files', 'sign-files', 'violet'], ['movies', 'Movies', 'sign-movies', 'pink', 1]];
const QUICK = [['activity', 'Activity', 'M6 16V11a6 6 0 0 1 12 0v5l1.500 2h-15zM10 20.500h4'], ['help', 'Request help', 'M12 3a9 9 0 1 0 .01 0M12 8.500a3.500 3.500 0 1 0 .01 0M5.800 5.800l3.700 3.700M14.500 14.500l3.700 3.700M18.200 5.800l-3.700 3.700M9.500 14.500l-3.700 3.700'], ['settings', 'Settings', 'M4 7h9M17 7h3M4 17h3M11 17h9M15 4.500v5M9 14.500v5']];
const plain = new URLSearchParams(location.search).has('plain');
const view = { size: 'hd', zoom: 1, show: '' };
let P, state, win, asked = null, said = '', hush, wasLit = new Set();
const $ = id => document.getElementById(id);

/** id, place (which sign is lit), title, state(show) -> a fresh state, shows [[id, words]], draw(state, shape), on {name(state, ...args)},
 *  roomy: little on the page, so all of it is larger in a big window (pieces::page_roomy),
 *  buddyAway: the buddy is on the page itself, so not on the signpost */
function PAGE(def) {
  P = def; win = $('win'); document.title = `${def.title} · Banada drawing`;
  const [show, size] = location.hash.slice(1).split('-');
  if (P.shows?.some(([id]) => id === show)) view.show = show; else view.show = P.shows?.[0][0] ?? '';
  if (WINDOWS[size]) view.size = size;
  state = P.state?.(view.show) ?? {};
  if (plain) document.body.classList.add('plain');
  addEventListener('resize', paint); document.fonts.ready.then(paint); paint();
}
/** Short words at the bottom, for something that isn't visible where it happened. */
function say(words) { said = words; clearTimeout(hush); hush = setTimeout(() => { said = ''; paint(); }, 2600); }
/** Put a question() over the page; ask(null) takes it away. */
function ask(html) { asked = html; }

function paint() {
  const [W, H] = plain ? [innerWidth, innerHeight] : WINDOWS[view.size], w = W / view.zoom, h = H / view.zoom;
  const kind = w < 1200 || h < 800 ? 'small' : w >= 2600 && h >= 1200 ? 'large' : 'usual', room = { small: 176, usual: 240, large: 272 }[kind], pw = w - room, ph = h - 36;
  // One comfortable size, as pieces::Size: smaller in a small window, never past 1.3.
  const narrow = pw < 1080, size = narrow ? Math.max(.8, Math.min(pw / 980, 1)) : Math.max(.78, Math.min(pw / 1600, ph / 1000, 1.3));
  // A page with little on it grows in a big window, as pieces::Size::roomy.
  const wide = !narrow && pw / size > 2100, u = P.roomy && !narrow ? Math.max(size, Math.min(pw / (wide ? 1800 : 1380), ph / 950, 1.6)) : size, shape = { narrow, tiny: pw < 700, vast: wide, w: pw / u, h: ph / u };
  const old = [...win.querySelectorAll('.pg,.col')].map(e => e.scrollTop), focus = document.activeElement?.id, caret = document.activeElement?.selectionStart;
  const at = `left:${room}px;top:36px;width:${shape.w}px;height:${shape.h}px;right:auto;bottom:auto;transform:scale(${u})`;
  win.className = `win ${kind}${h < 600 ? ' low' : ''}`; win.style.cssText = `width:${w}px;height:${h}px;--room:${room}px`;
  win.innerHTML = `<div class="pg${narrow ? ' narrow' : ''}${shape.tiny ? ' tiny' : ''}${shape.vast ? ' vast' : ''}" style="${at}">${P.draw(state, shape)}</div>
    <div class="chrome"><svg viewBox="0 0 120 20"><path d="M10 10h9M55 5.500h9v9h-9zM101 5.500l9 9M110 5.500l-9 9"/></svg></div>${signpost()}
    ${asked ? `<div class="veil" style="${at}">${asked}</div>` : ''}${P.over?.(state, w, h) ?? ''}${said ? `<div class="toast" role="status">${said}</div>` : ''}`;
  win.querySelectorAll('.pg,.col').forEach((e, i) => { e.scrollTop = old[i] ?? 0; });
  const lit = new Set(); win.querySelectorAll('.key.lit').forEach(k => { lit.add(k.dataset.a); if (!wasLit.has(k.dataset.a)) k.classList.add('fresh'); }); wasLit = lit;
  if (focus && $(focus)) { $(focus).focus({ preventScroll: true }); $(focus).setSelectionRange?.(caret, caret); }
  if (plain) { win.style.transform = `scale(${view.zoom})`; return; }
  const pickOf = (words, list, on, act) => list.length < 2 ? '' : `<div class="grp"><span>${words}</span>${list.map(([id, t]) => `<button data-v="${act}:${id}" aria-pressed="${String(id) === String(on)}">${t}</button>`).join('')}</div>`;
  $('controls').innerHTML = pickOf('Show', P.shows ?? [], view.show, 'show') + pickOf('Window', Object.entries(WINDOWS).map(([k, [a, b]]) => [k, `${a} × ${b}`]), view.size, 'size') + pickOf('Zoom', [[1, '100%'], [1.25, '125%'], [1.5, '150%']], view.zoom, 'zoom');
  const by = Math.min(1, $('controls').clientWidth / W); win.style.transform = `scale(${by * view.zoom})`; $('frame').style.cssText = `width:${W * by}px;height:${H * by}px`;
}
const signpost = () => `<nav class="signs"><div class="post"></div><div class="logo">Banada</div><div class="mid">${SIGNS.map(([id, w, p, c, gap], i) => `<button class="it c-${c}${i % 2 ? ' odd' : ''}${gap ? ' gap' : ''}${P.place === id ? ' on' : ''}" data-a="away"><svg viewBox="0 0 200 56" preserveAspectRatio="none"><path d="M8 3H176L197 28 176 53H8Q3 53 3 48V8Q3 3 8 3Z" vector-effect="non-scaling-stroke"/></svg>${art(p)}<span>${w}</span></button>`).join('')}</div><div class="snow"></div>${P.buddyAway ? '' : art('kit/fox', 0, 'buddy')}<div class="quick">${QUICK.map(([id, w, d]) => `<button class="${P.place === id ? 'on' : ''}" data-a="away" data-tip="${w}" aria-label="${w}"><svg class="icon" viewBox="0 0 24 24"><path d="${d}"/></svg></button>`).join('')}</div></nav>`;

document.addEventListener('click', e => {
  const v = e.target.closest('[data-v]');
  if (v) { const [k, x] = v.dataset.v.split(':'); view[k] = k === 'zoom' ? +x : x; if (k === 'show') { state = P.state?.(x) ?? {}; asked = null; } try { history.replaceState(null, '', `#${view.show}-${view.size}`); } catch { /* a file kept elsewhere has no address to change */ } return paint(); }
  if (e.target.classList.contains('veil')) { asked = null; P.on?.shut?.(state); return paint(); }
  const b = e.target.closest('[data-a]'); if (!b || b.disabled) return;
  const [name, ...args] = b.dataset.a.split(':');
  if (name === 'close') asked = null; else P.on?.[name]?.(state, ...args);
  // A pressed key is seen going down before the page changes under it.
  if (b.matches('.go,.key')) setTimeout(paint, 70); else paint();
});
document.addEventListener('input', e => { if (e.target.id && state) { state[e.target.id] = e.target.value; paint(); } });
document.addEventListener('keydown', e => { if (e.key === 'Escape') { asked = null; P.on?.shut?.(state); paint(); } });
document.addEventListener('pointerover', e => {
  if (!win) return; win.querySelector('.tip')?.remove();
  const el = e.target.closest?.('[data-tip]'); if (!el) return;
  const k = win.getBoundingClientRect(), z = k.width / win.offsetWidth, b = el.getBoundingClientRect(), t = document.createElement('div');
  t.className = `tip c-${el.dataset.tipColor ?? 'cyan'}`; t.innerHTML = `${el.dataset.tipTitle ? `<b>${esc(el.dataset.tipTitle)}</b>` : ''}${esc(el.dataset.tip)}`; win.append(t);
  const mid = (b.left + b.width / 2 - k.left) / z, w = t.offsetWidth, x = Math.max(8, Math.min(mid - w / 2, win.offsetWidth - w - 8)), under = (b.bottom - k.top) / z + 14, over = under + t.offsetHeight > win.offsetHeight - 8;
  t.style.left = `${x}px`; t.style.top = `${over ? (b.top - k.top) / z - t.offsetHeight - 12 : under}px`; t.style.setProperty('--tail', `${mid - x}px`); t.classList.toggle('over', over);
});
