// node render.js OUT [name...]: every thing as NAME.png with NAME.json beside it, for
// scripts/pack_places.py, and sheet.png to look at. Needs Playwright.
const { chromium } = require('playwright'), fs = require('fs'), path = require('path');
// The isle-* things (square on the Minecraft page's island) come only when named: the app has none yet.
// How many of the app's model units each is wide: other code places things by them.
const UNITS = { 'igloo-awake': 22.74, 'igloo-asleep': 22.74, 'campfire-a': 21.69, 'campfire-b': 21.69, spruce: 12.62, 'great-spruce': 12.4, lantern: 7.55, gate: 23.09, 'bell-frame': 20.5, bell: 7.4, bandstand: 22.33, 'snow-walrus': 23, 'wishing-hole': 23, lighthouse: 15.5, harbour: 27.24, 'long-table': 27.14, 'square-lantern': 5, 'flag-cyan': 11.8, 'flag-amber': 11.8, 'flag-violet': 11.8, 'flag-mint': 11.8,
  // What the Snow Market sells
  sled: 21.49, snowman: 20.1, 'fishing-hole': 25.11, 'paper-star': 15.45, 'ice-rink': 32.58, mailbox: 17.05, kite: 16.79, snowdrops: 23.46, 'snow-lantern': 18.57, stovepipe: 3.15, 'vane-fish': 5.01, 'vane-post': 3.44, 'stone-stack': 13.77, 'deck-chair': 13.89, 'fish-rack': 19.51, 'ice-window': 3.79, 'ice-window-dark': 3.79, 'snow-fort': 21.45, balloon: 13.79, tern: 25.1, boardwalk: 12.09, 'sky-lantern': 9.56, cocoa: 14.27, 'lights-string': 84, 'lights-aurora': 84, 'lights-lanterns': 84, 'lights-icicle': 84, 'path-lamps': 84, vane: 60, moon: 48, snowfall: 80, paws: 88, bunting: 84, firework: 59, sparkler: 58, paw: 22, 'flake-cyan': 22, 'flake-violet': 22 };
(async () => {
  const [out, ...only] = process.argv.slice(2), browser = await chromium.launch();
  const page = await browser.newPage({ viewport: { width: 1700, height: 1700 } });
  page.on('pageerror', e => { console.log(e.message); process.exitCode = 1; });
  await page.goto('file://' + __dirname + '/render.html');
  fs.mkdirSync(out, { recursive: true });
  for (const name of await page.evaluate(() => Object.keys(THINGS))) {
    if (only.length ? !only.includes(name) : name.startsWith('isle-')) continue;
    const got = await page.evaluate(n => { const p = picture(THINGS[n]); return { png: p.canvas.toDataURL('image/png'), size: p.size, foot: p.foot, unit: p.unit }; }, name);
    fs.writeFileSync(path.join(out, name + '.png'), Buffer.from(got.png.split(',')[1], 'base64'));
    const round = v => Math.round(v * 1000) / 1000;
    fs.writeFileSync(path.join(out, name + '.json'), JSON.stringify({ size: got.size, foot: got.foot.map(round), unit: got.unit || round(got.size[0] / (UNITS[name] ?? 14)) }));
  }
  await page.evaluate(() => {
    document.body.style.cssText = 'margin:0;background:#1c2f7a;display:flex;flex-wrap:wrap;gap:16px;padding:16px;align-items:flex-end';
    for (const n in THINGS) { const c = picture(THINGS[n]).canvas; c.style.width = Math.max(130, (THINGS[n][1] || c.width / 2.5) * 1.25) + 'px'; document.body.append(c); }
  });
  await page.screenshot({ path: path.join(path.dirname(path.resolve(out)), 'sheet.png') });
  await browser.close();
})();
