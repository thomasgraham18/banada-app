// Draws Banada's neon icons as see-through PNGs: node scripts/neon_icons/pack.js FOLDER (needs playwright),
// then scripts/pack_icons.py FOLDER. NAME.png is 256 px, NAME.small.png the simpler drawing for small sizes.
const {chromium}=require('playwright'),fs=require('fs'),path=require('path'),{icon,DRAW}=require('./icons.js'),out=process.argv[2];
const NAMES={home:'icon-home',games:'icon-games',minecraft:'sign-minecraft',mods:'sign-mods',files:'sign-files',movies:'sign-movies',igloo21:'igloo-21',pot:'igloo-21-pot',holdem:'holdem',plinko:'plinko',sardine:'sardine',salmon:'salmon',jelly:'jelly',market:'icon-market',pantry:'icon-pantry',
  look:'icon-look',open:'icon-open',sound:'icon-sound',friends:'icon-friends',pc:'icon-pc',updates:'icon-updates',help:'icon-help',credits:'icon-credits',check:'icon-check',disk:'icon-disk',winutil:'icon-winutil',hours:'icon-hours',downloads:'icon-downloads',send:'icon-send'};
for(const k in DRAW)if(/^(trophy|feat|pennant)-/.test(k))NAMES[k]=k.replace('pennant','keep-pennant');
for(const k of ['snowballs','spyglass','plinth','ledger','founding','year','globe','tusk','crown'])NAMES[k]='keep-'+k;
(async()=>{const cube=require('../../assets/brand/neon-cubes/source/cube.js').icon;
  const b=await chromium.launch(),font=fs.readFileSync(path.join(__dirname,'../../ui/assets/fonts/DMMono-Medium.ttf')).toString('base64');
  const p=await b.newPage({viewport:{width:256,height:256}});fs.mkdirSync(out,{recursive:true});
  await p.setContent(`<style>@font-face{font-family:"DM Mono";src:url(data:font/ttf;base64,${font})}*{margin:0}svg{display:block}</style><p style="font-family:'DM Mono'">21AK</p><div></div>`);await p.evaluate(()=>document.fonts.ready);
  const shot=async(svg,px,file)=>{await p.setViewportSize({width:px,height:px});await p.evaluate(s=>document.body.innerHTML=s,svg);await p.screenshot({path:path.join(out,file),omitBackground:true})};
  for(const [k,n] of Object.entries(NAMES)){await shot(icon(k,256),256,n+'.png');await shot(icon(k,128,44),128,n+'.small.png')}
  // The game room's blocks in pieces, so that they can play: the block alone, then each piece.
  const moving={};
  for(const k of ['igloo21','pot','holdem','plinko']){const kinds=[];await shot(icon(k,256,0,'base',kinds),256,NAMES[k]+'-base.png');moving[NAMES[k]]=kinds;
    for(let i=0;i<kinds.length;i++)await shot(icon(k,256,0,i),256,NAMES[k]+'-part'+i+'.png')}
  fs.writeFileSync(path.join(out,'moving.json'),JSON.stringify(moving));
  await shot(cube('banada',256),256,'icon-bricks.png');await shot(cube('banada',128,40),128,'icon-bricks.small.png');
  // The shell is round, not a block: its own drawing, and a picture wider than it is tall.
  const {shell}=require('./shell.js');
  for(const [small,px,file] of [[0,384,'shell.png'],[1,160,'shell.small.png']]){const s=shell(small),h=Math.round(px*s.ratio);
    await p.setViewportSize({width:px,height:h});await p.evaluate(v=>document.body.innerHTML=v,s.svg(px));await p.screenshot({path:path.join(out,file),omitBackground:true})}
  await b.close()})()
