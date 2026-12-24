// Draws the chip sets into the app's files.
//   node bake.js <out folder> [set,set]     the app's files: ui/assets/chips
//   node bake.js --sheet <file.png> [sets]  one picture to look at
// Needs Playwright with its Chromium.
const { chromium } = require('playwright');
const fs = require('fs'), http = require('http'), path = require('path');

const KINDS = { '.html': 'text/html', '.js': 'text/javascript', '.webp': 'image/webp' };
// The plain chips are called `standard` in the drawing.
const inApp = set => (set === 'standard' ? 'plain' : set);
const bytes = url => Buffer.from(url.split(',')[1], 'base64');

(async () => {
  const args = process.argv.slice(2), toSheet = args[0] === '--sheet';
  if (toSheet) args.shift();
  const [out, chosen] = args;
  if (!out) throw new Error('Say where the pictures go.');
  const server = http.createServer((ask, answer) => {
    const file = path.join(__dirname, path.normalize(new URL(ask.url, 'http://x').pathname));
    if (!fs.existsSync(file)) return answer.writeHead(404).end();
    answer.writeHead(200, { 'content-type': KINDS[path.extname(file)] || 'application/octet-stream' }).end(fs.readFileSync(file));
  });
  await new Promise(ok => server.listen(0, '127.0.0.1', ok));
  const browser = await chromium.launch();
  const open = async () => {
    const page = await browser.newPage();
    page.on('pageerror', e => { console.error(e.message); process.exitCode = 1; });
    await page.goto(`http://127.0.0.1:${server.address().port}/bake.html`);
    await page.waitForFunction('window.ready', null, { timeout: 15000 });
    return page;
  };
  const first = await open();
  const sets = chosen ? chosen.split(',') : await first.evaluate('Object.keys(NEW)');
  if (toSheet) {
    fs.writeFileSync(out, bytes(await first.evaluate(s => sheet(s), sets)));
  } else {
    fs.mkdirSync(out, { recursive: true });
    const jobs = sets.flatMap(set => [0, 1, 2, 3, 4, 5].map(v => [set, v]));
    const work = async page => {
      for (let job; (job = jobs.shift());) {
        const made = await page.evaluate(([set, v]) => files(set, v), job);
        for (const part in made) fs.writeFileSync(path.join(out, `${inApp(job[0])}-${job[1]}-${part}.webp`), bytes(made[part]));
      }
    };
    await Promise.all([first, await open(), await open()].map(work));
  }
  await browser.close();
  server.close();
})();
