// What the approved Plinko page plays for four small sets of falls, note by note
// and as sound, so that the app can be held to it (client/src/services/plinko_sounds/tests.rs).
//
//     node scripts/plinko_page_sound.js <the page's sound.js> <folder>
//
// Needs Playwright with Chromium: the sound is made by the browser itself, offline.
const fs = require('fs'), [, , source, folder] = process.argv;
const { chromium } = require('playwright');

let code = fs.readFileSync(source, 'utf8');
const hook = 'if (!b || live > 72) return;';
if (!code.includes(hook)) throw new Error('sound.js is not the page we know');
code = code.replace(hook, hook + ' heard.push([ac.currentTime + at, Object.keys(made).find(k => made[k] === b), v]);');

async function render(name) {
  const LONG = { one: 240, ten: 270, sixty: 480, slots: 720 }[name], [chips, apart] = { one: [1, 1], ten: [10, 6], sixty: [60, 3], slots: [0, 1] }[name];
  const cues = Array.from({ length: LONG }, () => []), crowd = new Array(LONG).fill(0), side = (right, row) => (2 * right - row) * 40 / 700;
  for (let i = 0; i < chips; i++) {
    const from = 12 + i * apart; let right = 0;
    for (let row = 0; row < 12; row++) {
      const r = right; cues[from + 18 + row * 8 + (i * 7 + row * 5) % 5].push(() => Sound.peg(row, side(r, row), 2 * r - row));
      right += ((i * 73 + 41) * (row * 31 + 17) >> 4) & 1;
    }
    const lands = from + 18 + 96 + 8, k = right; cues[lands].push(() => Sound.land([100, 10, 4, 2, 1, .4, .2, .4, 1, 2, 4, 10, 100][k], side(k, 12)));
    for (let f = from; f < lands; f++) crowd[f]++;
  }
  if (name === 'sixty') cues[12].push(() => Sound.rain());
  if (name === 'slots') { for (const [at, pay] of [[12, 2], [102, 4], [192, 10], [312, 100]]) cues[at].push(() => Sound.land(pay, .3)); cues[540].push(() => Sound.close()); for (let i = 0; i < 4; i++) cues[640 + 10 * i].push(() => Sound.block(5 + i)); }
  const ac = new OfflineAudioContext(2, LONG / 60 * 44100, 44100); let now = 0;
  Object.defineProperty(ac, 'state', { get: () => 'running' }); Object.defineProperty(ac, 'currentTime', { get: () => now });
  const start = OfflineAudioContext.prototype.startRendering; window.AudioContext = function () { return ac; }; heard.length = 0;
  Sound.wake();
  for (let f = 0; f < LONG; f++) if (cues[f].length) ac.suspend(Math.floor(f / 60 * 44100 / 128) * 128 / 44100).then(() => { now = f / 60; Sound.crowd(crowd[f]); cues[f].forEach(c => c()); return OfflineAudioContext.prototype.resume.call(ac); });
  const out = await start.call(ac), l = out.getChannelData(0), r = out.getChannelData(1), both = new Float32Array(l.length * 2);
  l.forEach((x, i) => { both[2 * i] = x; both[2 * i + 1] = r[i]; });
  const bytes = new Uint8Array(both.buffer); let s = ''; for (let i = 0; i < bytes.length; i += 32768) s += String.fromCharCode(...bytes.subarray(i, i + 32768));
  return { pcm: btoa(s), heard: heard.map(([t, id, v]) => `${Math.round(t * 100)} ${id.replace(/^ours\w*?k(\d)\/([\d.]+)\/\d$/, (_, k, w) => `k${k}/${Math.round(w * 100)}`)} ${v.toFixed(3)}\n`).join('') };
}

(async () => {
  const browser = await chromium.launch(); fs.mkdirSync(folder, { recursive: true });
  await Promise.all(['one', 'ten', 'sixty', 'slots'].map(async name => {
    const page = await browser.newPage(); page.on('pageerror', e => { throw e; });
    await page.setContent('<!doctype html>'); await page.evaluate(() => { window.heard = []; }); await page.addScriptTag({ content: code + '\nwindow.Sound = Sound;' });
    const { pcm, heard } = await page.evaluate(render, name);
    fs.writeFileSync(`${folder}/${name}.raw`, Buffer.from(pcm, 'base64')); fs.writeFileSync(`${folder}/${name}.txt`, heard);
    console.log(name, heard.split('\n').length - 1, 'sounds');
  }));
  await browser.close();
})();
