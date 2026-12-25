// Draws every PNG and SVG in the folder above from cube.js. Needs Playwright with Chromium.
//   node assets/brand/neon-cubes/source/render.js && python scripts/icons.py
const {chromium}=require('playwright'),fs=require('fs'),path=require('path'),{icon}=require('./cube.js');
const OUT=path.join(__dirname,'..');
// Discord shows a circle: the block smaller, on Banada's night sky.
const discord=()=>{const stars=[[180,230],[300,120],[760,150],[880,330],[140,560],[900,620],[250,820],[800,850],[520,70]].map(([x,y],i)=>`<circle cx="${x}" cy="${y}" r="${i%3+2}" fill="#dfe8ff" opacity="${.4+i%3*.2}"/>`).join('');
  return `<div style="position:relative;width:1024px;height:1024px;background:radial-gradient(circle at 50% 58%,#1c2f78,#0b1236 52%,#070b1f 78%)"><svg style="position:absolute" width="1024" height="1024">${stars}</svg><div style="position:absolute;left:182px;top:172px">${icon('banada',660).replace(/ stroke="#070b1f" stroke-width="[\d.]+"/g,'')}</div></div>`};
(async()=>{
  const browser=await chromium.launch(),page=await browser.newPage();
  const shot=async(name,size,html)=>{await page.setViewportSize({width:size,height:size});await page.setContent(`<style>*{margin:0}svg{display:block}</style>${html}`);await page.screenshot({path:path.join(OUT,name),omitBackground:true})};
  for(const app of ['banada','admin','panel','mc']){
    for(const n of [16,20,24,32,40,48,64,128,256,512])await shot(`${app}-${n}.png`,n,icon(app,n));
    await shot(`${app}-small-256.png`,256,icon(app,256,32));
    await shot(`${app}-small-64.png`,64,icon(app,64,32));
    fs.writeFileSync(path.join(OUT,`${app}.svg`),icon(app,256)+'\n');
    fs.writeFileSync(path.join(OUT,`${app}-small.svg`),icon(app,256,32)+'\n');
  }
  await shot('banada-1024.png',1024,icon('banada',1024));
  await shot('banada-discord-1024.png',1024,discord());
  await browser.close();
})();
