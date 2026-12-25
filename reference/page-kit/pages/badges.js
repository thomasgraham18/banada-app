// The new neon level badges, copied from the thread that draws them (not approved yet). One square, no number: "Level 23" stands beside it.
// Two units of glow reach past the 100 x 100 square, so the picture is 108 wide with the square in its middle.
window.badge = (() => {
const C={cyan:'#7ff0ff',coral:'#ff8a7a',mint:'#5ef2c2',amber:'#ffb36b',violet:'#b49cff',pink:'#ff7fb8',warm:'#fff3e0',gold:'#ffd36b',blue:'#8fb6ff',snow:'#dfe8ff',bg:'#070b1f',line:'#5d6792'};
const BEAST={ice:{c:C.cyan,p:0},yeti:{c:C.blue,p:1},kraken:{c:C.pink,p:6},mothman:{c:C.violet,p:2},minotaur:{c:C.amber,p:3},griffin:{c:'#b9ec7d',p:4},cerberus:{c:'#ff6a5c',p:5},megalodon:{c:'#4f9bff',p:7},dragon:{c:C.cyan,p:8},fenrir:{c:C.mint,p:9},walrus:{c:C.gold,p:10},delta:{c:C.mint,p:11},seals:{c:C.cyan,p:11},recon:{c:C.amber,p:11},soar:{c:C.violet,p:11},jtf2:{c:C.coral,p:11}};
const rank=p=>p>=10?3:p>=7?2:p>=4?1:0;
const mix=(a,b,t)=>{const h=s=>[1,3,5].map(i=>parseInt(s.substr(i,2),16)),x=h(a),y=h(b);return '#'+x.map((v,i)=>Math.round(v*t+y[i]*(1-t)).toString(16).padStart(2,'0')).join('')};
const svg=(b,px)=>`<svg viewBox="0 0 100 100" width="${px}" height="${px}" style="overflow:visible;display:block">${b}</svg>`;
const L=(d,c,w,o='')=>`<path d="${d}" stroke="${c}" stroke-width="${w}" fill="none" stroke-linejoin="round" stroke-linecap="round" ${o}/>`;
const neon=(d,c,w=2.4,fill,glow=1)=>(glow?L(d,c,w*4.2,`opacity="${.07*glow}"`)+L(d,c,w*2.4,`opacity="${.15*glow}"`):'')+`<path d="${d}" stroke="${c}" stroke-width="${w}" fill="${fill||'none'}" stroke-linejoin="round" stroke-linecap="round"/>`;
const mir=s=>s+`<g transform="translate(100 0) scale(-1 1)">${s}</g>`;
// A figure's cap height is .7 of its size, so half of that under the middle centres it.
const num=(n,x,y,size,c,wide)=>{n=String(n);const s=Math.min(size,wide/(n.length*.6));return `<text x="${x}" y="${(y+s*.35).toFixed(2)}" font-family="DM Mono" font-weight="500" font-size="${s}" fill="${c}" text-anchor="middle">${n}</text>`};

/* ---------- blocks: a head of cubes on a block that carries the number ---------- */
const DIM='#9aa7d8',TUSK='#d5daee',ring=(x,y,q)=>`M${x-q} ${y}A${q} ${q} 0 1 1 ${x+q} ${y}A${q} ${q} 0 1 1 ${x-q} ${y}Z`;
const SNOUT=[['m','M50 48C53 43 66 45 67 52C67 59 55 60 50 54',DIM,2],['m','M56 58L55.5 71L62 57',TUSK,2],['m','M69 51L83 47M69 55L83 57',DIM,1.3],['s','M46.5 44.5L53.5 44.5L50 48Z',DIM,1.3,DIM]];
const FACES={
 delta:()=>[['m','M50 13Q71 13 75 35L71 39L50 33',DIM,2.2],['m','M71 39L73 48',DIM,2],['s','M46.5 21L53.5 21L53.5 30L46.5 30Z',DIM,1.6],['m',ring(55.2,38,4.3),C.mint,2,mix(C.mint,C.bg,.55)],['m',ring(65.6,39.5,4.3),C.mint,2,mix(C.mint,C.bg,.55)],...SNOUT],
 seals:()=>[['m','M50 12Q71 12 74 33L73 42',DIM,2.2],['m','M50 26L65 26Q73 26 72 34Q71 43 62 43L55 42L50 39',C.cyan,2.4,mix(C.cyan,C.bg,.18)],['m','M55 35L65 31.5L63 37L57 38Z',C.warm,1.1,C.warm],['m','M73 45Q86 46 85 57Q84 68 70 65',C.cyan,2],...SNOUT.filter((_,i)=>i!==2)],
 recon:()=>[['m','M50 12Q67 11 68 24',DIM,2.2],['m','M50 24L67 24Q79 27 86 39Q72 31.5 50 31',C.amber,2.3,mix(C.amber,C.bg,.16)],['m','M73 38L73 42L70 48',DIM,2.2],['m','M54.5 39L65 35.5L63 41L56.5 42Z',C.amber,1.1,C.amber],['m','M66.5 43L71.5 39.5M66.5 47L71.5 43.5',C.amber,1.9],...SNOUT],
 soar:()=>[['m','M50 8L87 8',C.violet,1.9],['s','M50 8L50 13',C.violet,1.9],['m','M50 13Q73 13 76 35L78 38L77 49L71 51L70 42',DIM,2.2],['m','M50 25L65 25Q73 26 71 35Q69 42 61 42L55 41L50 38',C.violet,2.4,mix(C.violet,C.bg,.5)],['m','M55 29.5L63 29.5',C.warm,1.5],['s','M75 51Q74 62 66 62',DIM,1.7],...SNOUT.filter((_,i)=>i!==2)],
 jtf2:()=>[['m','M50 11Q71 11 74 32L74 50L66 62',DIM,2.2],['m','M50 32L66 31Q71 32 70 38Q68 43 62 43L50 43',DIM,1.7],['m','M54.5 38L65 34L63 39.5L56.5 40.5Z',C.warm,1.1,C.warm],['m','M50 13L52 16.5L54.4 15.4L53.8 20L57.6 18.4L57 21L59.2 22L55 25.4L55.4 27L50.7 26.4L50.7 30L50 30Z',C.coral,.8,C.coral],...SNOUT.filter((_,i)=>i!==2)],
 mothman:()=>[['m','M62 33L80 22L87 35L80 43L85 55L71 60L62 53',C.violet,2.4],['m','M50 26L59 27L65 37L62 52L55 62L50 64',C.snow,2.4],['m','M55 26L60 14L69 8M58 19L66 20M60.5 14L57 8',C.snow,1.8],['m','M52.8 41L57 35L62.5 38L61 46L55 48Z',C.coral,1.2,C.coral],['m','M50 54L57 52.5L55 58.5L53 53.4',C.warm,1.6],['m','M75 34L79 38L75 42L71 38Z',C.pink,1.4]],
 minotaur:()=>[['m','M61 24L74 24L80 9L87 20L82 33L65 35',C.warm,2.4],['m','M50 19L61 23L65 35L62 48L62 58L56 66L50 67',C.amber,2.6],['m','M65 38L79 40L64 45',C.amber,2],['m','M53 36L62.5 31.5L61 38L56 39.5Z',C.coral,1.2,C.coral],['m','M50 46L58 47L62 52',C.amber,1.6],['m','M53 53L57 51.5L56 55.5Z',C.amber,1.2,C.amber],['s','M46 58Q45 65.5 50 65.5Q55 65.5 54 58',C.gold,2]],
 griffin:()=>[['m','M50 12L55 20L61 13L63 22L73 19L70 29L82 31L74 38L84 44L73 47L79 57L68 55L64 64L58 58',C.snow,2.4],['m','M50 32L57 34L67 27',C.amber,2.2],['m','M54.5 37L66 31.5L64 38.5L58 40Z',C.mint,1.2,C.mint],['m','M50 41L57 44L59 51L56 57L50 69',C.amber,2.4],['m','M50 56L56 52',C.amber,1.6]],
 cerberus:()=>[['m','M67 27L71 27L79 15L82 30L88 37L85 48L77 59L70 58L64 52','#ff6a5c',2.2],['m','M72 38L81 34.5L79 40L74.5 41Z',C.amber,1.1,C.amber],['m','M70 49L80 47.5L77 53L75 48.6',C.warm,1.5],['m','M50 23L56 23L63 9L67 26L69 36L63 49L58 62L50 66','#ff6a5c',2.6],['m','M53 36L64 30.5L62 38L56.5 39.5Z',C.amber,1.2,C.amber],['s','M45.5 45L54.5 45L50 49.5Z','#ff6a5c',1.4,'#ff6a5c'],['m','M50 54L59.5 52L57 60L54.5 53.6',C.warm,1.7]],
 megalodon:()=>[['m','M50 8Q54 18 57 23L67 29L74 41L71 56L61 66L50 69','#4f9bff',2.6],['m','M75 45L88 56L72 57','#4f9bff',2.2],['m','M57 37L67.5 31L66 37.5L60 39.5Z',C.coral,1.2,C.coral],['m','M50 44L59 45.5L66 52L60 61L50 63.5',C.coral,1.9],['m','M50 44L52.5 49.5L55 45L58 50.5L60.5 46.5M50 63.5L52.5 57.5L55 62.5L57.5 56.5L60 61',C.warm,1.5]],
 dragon:()=>[['m','M58 24L69 12L77 11L69 28',C.snow,2.2],['m','M71 34L87 28L74 41L85 49L67 47',C.cyan,2.1],['s','M46 23L50 12L54 23',C.snow,2],['m','M50 23L58 24L69 28L72 37L65 46L63 55L57 65L50 67',C.cyan,2.6],['m','M53 37L66 31.5L63 39L57 40.5Z',C.warm,1.2,C.warm],['m','M50 43L56 45L60 50',C.cyan,1.5],['m','M53 51L56.5 49.5',C.cyan,2],['m','M50 57L59 55.5L57 62L54.8 56.2',C.warm,1.6]],
 ice:()=>[...[['M50 14L74 20L80 44L70 64L50 68',C.cyan,2.4],['M50 24L65 28L69 44L62 56L50 59',C.cyan,1.3]].map(a=>['m',...a]),['m','M55 41L63 38L62 44L57 45Z',C.warm,1.2,C.warm],['s','M60 14L56 22L62 27',C.cyan,1.3],['s','M24 52L31 50L33 56',C.cyan,1.3]],
 yeti:()=>[['m','M50 22L58 18L60 24L68 21L68 28L77 28L73 35L82 40L75 45L80 53L72 55L73 63L64 61L60 68L50 64',C.snow,2.4],['m','M64 22L69 10L76 13L74 22',C.cyan,2.4],['m','M50 30L60 31L66 36L65 50L58 58L50 58',C.blue,1.8],['m','M54 39L63 36L62 42L56 43Z',C.amber,1.2,C.amber],['m','M50 49L59 49L57 55L54.5 49.4',C.warm,1.8],['s','M48 44L52 44L50 46Z',C.blue,1.4,C.blue]],
 kraken:()=>[['m','M50 11L58 19L64 30L64 42L59 50L50 53',C.pink,2.6],['m','M62 25L73 19L72 33L64 36',C.violet,2],['m','M52.5 37L61 32L60 40L54 42Z',C.amber,1.2,C.amber],['s','M46.5 46L53.5 46L50 51Z',C.violet,1.6],['m','M61 48C70 50 76 46 77 40C78 34 86 35 85 42C84 53 74 58 63 56',C.pink,2.4],['m','M55 53C58 62 68 60 74 60C82 60 83 68 76 68C64 69 54 69 51 55',C.pink,2.4],['m','M56 23L56.1 23M59 27L59.1 27',C.warm,2]],
 fenrir:()=>[['m','M50 24L58 23L70 10L74 28L82 38L76 40L80 50L70 52L62 64L50 68',C.mint,2.6],['m','M66 20L69 28L62 27',C.cyan,1.5],['m','M53 40L66 33L63 41L56 43Z',C.warm,1.2,C.warm],['m','M50 28L54 38L57 50L62 52',C.mint,1.6],['s','M45.5 49L54.5 49L50 53.5Z',C.mint,1.5,C.mint],['m','M50 57L60 55L57.5 62L55 56.4',C.warm,1.7],['s','M66 28L71 47',C.warm,1.6]],
 walrus:()=>[['m','M50 26L73 26L77 9L67 17L62 11L57 17L50 7',C.gold,2.6],['s','M50 16L53 20L50 24L47 20Z',C.coral,1.2,C.coral],['m','M71 27L76 38L71 47',C.violet,2.6],['m','M54 32L66 30',C.warm,2.4],['m','M55 37L64 36L63 41L57 41Z',C.amber,1.2,C.amber],['m','M50 45C53 40 66 42 67 49C67 56 55 57 50 51',mix(C.warm,C.violet,.55),2.2],['s','M46 41.5L54 41.5L50 45Z',C.coral,1.4,C.coral],['m','M56 55L55.5 69L62 54',C.warm,2.2],['m','M69 48L82 44M69 52L82 54',C.snow,1.4]],
};
const face=(b,k=1)=>FACES[b]().map(([m,d,c,w,fl])=>{const s=neon(d,c,w*k,fl,k>1?0:1);return m==='m'?mir(s):s}).join('');
const BLACK=new Set(['delta','seals','recon','soar','jtf2']),EDGE='#aab6e0';
function black(beast,n,{small,bare}={}){
 const sq=(a,q)=>`M${a+q} ${a}L${100-a-q} ${a}Q${100-a} ${a} ${100-a} ${a+q}L${100-a} ${100-a-q}Q${100-a} ${100-a} ${100-a-q} ${100-a}L${a+q} ${100-a}Q${a} ${100-a} ${a} ${100-a-q}L${a} ${a+q}Q${a} ${a} ${a+q} ${a}Z`;
 if(small)return `<path d="${sq(0,15)}" fill="#000" stroke="${EDGE}" stroke-width="3.6"/><g transform="translate(50 50) scale(1.12) translate(-50 -40)">${face(beast,1.4)}</g>`;
 let g='';for(let j=0;j<6;j++){const u=14+j*14.4;g+=`M${u} 3L${u} 9M${u} 97L${u} 91M3 ${u}L9 ${u}M97 ${u}L91 ${u}`}
 return `<path d="${sq(3,11)}" fill="#000"/>`+L(g,EDGE,.8,'opacity=".3"')+L(sq(9,7),EDGE,.8,'opacity=".4"')+L(sq(3,11),EDGE,3.6,'opacity=".12"')+L(sq(3,11),EDGE,1.1)
 +`<g transform="translate(50 ${bare?50:38}) scale(${bare?1.04:.84}) translate(-50 -39.5)">${face(beast)}</g>`+(bare?'':num(n,50,78.5,22,EDGE,74))}
function sign(beast,n,o={}){
 if(BLACK.has(beast))return black(beast,n,o);const {small}=o;
 if(small)return `<g transform="translate(50 50) scale(1.42) translate(-50 -40)">${face(beast,1.5)}</g>`;
 const {p}=BEAST[beast],r=rank(p),c=r===3?C.gold:beast==='ice'?C.line:BEAST[beast].c;const T=[0,7,9,9][r]||6;let s='';
 // The foot's plate stands in the frame, so all of it stays inside one square.
 const out='M14 3L86 3Q97 3 97 14L97 86Q97 97 86 97L14 97Q3 97 3 86L3 14Q3 3 14 3Z',i=r?9:0;
 s+=`<path d="${out}" fill="${mix(c,C.bg,r===3?.13:.07)}"/>`;
 if(r){const a=3,b=3+(r===1?4.5:6),q=11-(b-a)*.6;const inn=`M${b+q} ${b}L${100-b-q} ${b}Q${100-b} ${b} ${100-b} ${b+q}L${100-b} ${100-b-q}Q${100-b} ${100-b} ${100-b-q} ${100-b}L${b+q} ${100-b}Q${b} ${100-b} ${b} ${100-b-q}L${b} ${b+q}Q${b} ${b} ${b+q} ${b}Z`;
  if(r>1){const gap=[],lit=[];for(let j=0;j<6;j++){const u=14+j*14.4;gap.push(`M${u} 3L${u} ${b}M${u} 97L${u} ${100-b}M3 ${u}L${b} ${u}M97 ${u}L${100-b} ${u}`)}
   s+=`<path d="${out}${inn}" fill-rule="evenodd" fill="${mix(c,C.bg,r===3?.62:.3)}"/>`+L(gap.join(''),r===3?C.bg:c,r===3?1.6:1.2)}
  s+=neon(inn,c,1.2,null,0)}
 s+=neon(out,c,r?2.2:1.8,null,r===0?.6:1+r*.4);
 // Level 10 lights the lower corners, 25 all four, 50 a stud on every side. A Master has them all.
 const lv=r===3?50:n,co=(x,y)=>`<g transform="translate(${x?100:0} ${y?100:0}) scale(${x?-1:1} ${y?-1:1})">${neon('M3 21L3 14Q3 3 14 3L21 3',r===3?C.warm:mix(C.warm,c,.75),3.4)}</g>`;
 if(lv>=10)s+=co(0,1)+co(1,1);if(lv>=25)s+=co(0,0)+co(1,0);
 if(lv>=50)s+=[[50,3],[50,97],[3,50],[97,50]].map(([x,y])=>`<path d="M${x-5} ${y}L${x} ${y-5}L${x+5} ${y}L${x} ${y+5}Z" fill="${C.warm}" stroke="${C.bg}" stroke-width="1.4"/>`).join('');
 s+=`<g transform="translate(50 ${o.bare?50:r?38:39}) scale(${o.bare?(r>1?1.04:1.1):r>1?.84:r?.86:.93}) translate(-50 -39)">${face(beast)}</g>`;
 const y=r>1?77.5:r?79:82.5;if(!o.bare)s+=num(n,50,y,r?22:24,beast==='ice'?C.snow:r===3?C.gold:C.warm,r>1?74:80);
 return s}
return (beast, level) => 'data:image/svg+xml,' + encodeURIComponent(`<svg xmlns="http://www.w3.org/2000/svg" viewBox="-4 -4 108 108">${sign(beast, level, { bare: 1 })}</svg>`);
})();
