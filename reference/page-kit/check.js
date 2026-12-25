// Looks at a drawing at every window size and state, and says what is cramped, cut or shouting.
//   node check.js [index.html] [folder for the pictures]
const { chromium } = require('playwright'), path = require('path'), fs = require('fs'), { pathToFileURL } = require('url');
const file = path.resolve(process.argv[2] ?? path.join(__dirname, 'index.html')), out = path.resolve(process.argv[3] ?? '/tmp/page-shots');
const SIZES = [[960, 660], [1366, 768], [1720, 1300], [1920, 1080], [3440, 1440]];

// Runs in the page. Text is judged at the size it is really shown.
function faults() {
  const pg = document.querySelector('.pg'), top = document.querySelector('.veil') ?? pg, k = top.getBoundingClientRect().width / top.offsetWidth, found = [], hints = [], name = e => `"${(e.innerText || e.className).trim().replace(/\s+/g, ' ').slice(0, 34)}"`;
  if (pg.scrollWidth > pg.clientWidth + 1) found.push('the page is wider than its window');
  const over = document.querySelector('.veil'), root = over ?? pg, seen = e => { const b = e.getBoundingClientRect(); return b.width && b.height && getComputedStyle(e).visibility !== 'hidden'; };
  const calls = [...root.querySelectorAll('.go')].filter(seen); if (calls.length > 1) found.push(`${calls.length} coral buttons, one is the most`);
  const cards = [...pg.querySelectorAll('.card')]; if (cards.length > 1) found.push(`${cards.length} glowing cards, one is the most`);
  const lit = [...root.querySelectorAll('.key.lit')]; if (lit.length > 3) found.push(`${lit.length} lit keys`);
  for (const e of root.querySelectorAll('*')) {
    if (!seen(e)) continue;
    if (/^(BUTTON|H1|H2|H3|SPAN|P|SMALL)$/.test(e.tagName) && e.scrollWidth > e.clientWidth + 1 && getComputedStyle(e).display !== 'inline') found.push(`${name(e)} is cut or spills out`);
    if ([...e.childNodes].some(n => n.nodeType === 3 && n.data.trim())) { const px = parseFloat(getComputedStyle(e).fontSize) * k; if (px < 10.9) found.push(`${name(e)} is ${px.toFixed(1)} px, too small`); }
  }
  const press = [...root.querySelectorAll('button,input')].filter(seen).map(e => [e, e.getBoundingClientRect()]);
  const joined = '.places,.choice'; // these touch on purpose
  press.forEach(([a, p], i) => press.slice(i + 1).forEach(([b, q]) => {
    if (a.contains(b) || b.contains(a) || (a.closest(joined) && a.closest(joined) === b.closest(joined))) return;
    const dx = Math.max(p.left, q.left) - Math.min(p.right, q.right), dy = Math.max(p.top, q.top) - Math.min(p.bottom, q.bottom), solid = a.matches('.go,.key,.quiet') && b.matches('.go,.key,.quiet');
    if (dx < -1 && dy < -1) found.push(`${name(a)} and ${name(b)} overlap`); else if (solid && Math.max(dx, dy) < 9 * k) found.push(`${name(a)} and ${name(b)} are cramped`);
  }));
  // Pictures: cut by the box they stand in, or under words that are not theirs.
  const pictures = [...root.querySelectorAll('img')].filter(seen).map(e => [e, e.getBoundingClientRect()]), called = e => (e.getAttribute('src').startsWith('data:') ? 'a picture' : e.getAttribute('src').split('/').pop());
  for (const [e, b] of pictures) for (let up = e.parentElement; up && up !== pg; up = up.parentElement) {
    if (getComputedStyle(up).overflowX !== 'hidden' || up.matches('.col')) continue;
    const o = up.getBoundingClientRect(); if (b.left < o.left - 2 || b.right > o.right + 2 || b.top < o.top - 2 || b.bottom > o.bottom + 2) found.push(`${called(e)} is cut by its box`);
  }
  const words = [...root.querySelectorAll('h1,h2,h3,p,small,span,.stat')].filter(e => seen(e) && [...e.childNodes].some(n => n.nodeType === 3 && n.data.trim())).map(e => [e, e.getBoundingClientRect()]);
  words.forEach(([a, p], i) => words.slice(i + 1).concat(press.filter(([e]) => e.matches('.go,.key,.quiet'))).forEach(([b, q]) => {
    if (a.contains(b) || b.contains(a)) return;
    if (Math.min(p.right, q.right) - Math.max(p.left, q.left) > 3 && Math.min(p.bottom, q.bottom) - Math.max(p.top, q.top) > 3) found.push(`${name(a)} runs into ${name(b)}`);
  }));
  // Room left over: only a hint, some pages are short.
  if (!over) { const box = pg.getBoundingClientRect(), low = Math.max(...[...words, ...press, ...pictures].map(([, b]) => b.bottom)), empty = (box.bottom - low) / box.height; if (empty > .4) hints.push(`the lowest ${Math.round(empty * 100)}% of the window is empty`); }
  for (const c of cards) { const b = c.getBoundingClientRect(), all = [...words, ...press, ...pictures].filter(([e]) => c.contains(e)).map(([, r]) => r); const top = Math.min(...all.map(r => r.top)) - b.top, end = b.bottom - Math.max(...all.map(r => r.bottom)); if (Math.max(top, end) > 90 * k) hints.push(`the card has ${Math.round(Math.max(top, end))} px of nothing at its ${top > end ? 'top' : 'bottom'}`); }
  const text = pg.innerText; if (/—/.test(text)) found.push('a long dash in the words');
  return [[...new Set(found)], [...new Set(hints)]];
}

(async () => {
  fs.mkdirSync(out, { recursive: true });
  const browser = await chromium.launch(); let bad = 0;
  // Every size in its own tab, side by side.
  const said = await Promise.all(SIZES.map(async ([w, h]) => {
    const lines = [], tab = await browser.newPage({ viewport: { width: w, height: h }, reducedMotion: 'reduce' });
    tab.on('pageerror', e => { bad++; lines.push(`${w}x${h}: ${e.message}`); });
    await tab.goto(`${pathToFileURL(file)}?plain`);
    if (!await tab.evaluate(() => typeof P !== 'undefined' && !!P)) { await tab.close(); return lines.concat(`${w}x${h}: the page never called PAGE()`); }
    for (const show of await tab.evaluate(() => (P.shows ?? [['usual']]).map(s => s[0]))) {
      await tab.evaluate(async s => { view.show = s; state = P.state?.(s) ?? {}; asked = null; paint(); await document.fonts.ready; await Promise.all([...document.images].map(i => i.decode().catch(() => {}))); }, show);
      const lost = await tab.evaluate(() => [...document.images].filter(i => !i.naturalWidth).map(i => `no picture at ${i.getAttribute('src')}`));
      const [wrong, hints] = await tab.evaluate(faults), list = [...lost, ...wrong]; bad += list.length;
      await tab.screenshot({ path: path.join(out, `${show}-${w}x${h}.png`) });
      lines.push(`${show} ${w}x${h}: ${list.length ? `\n  ${list.join('\n  ')}` : 'fine'}${hints.length ? `\n  look: ${hints.join('\n  look: ')}` : ''}`);
    }
    await tab.close(); return lines;
  }));
  await browser.close(); console.log(said.flat().join('\n'));
  console.log(bad ? `${bad} to look at. Pictures in ${out}` : `Nothing found. Now look at the pictures yourself: ${out}`); process.exitCode = bad ? 1 : 0;
})();
