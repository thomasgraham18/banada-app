// Banada's neon block icons. icon(name, px, small) -> SVG text, see-through, square.
// Same method as assets/brand/neon-cubes/source/cube.js: flat-shaded boxes, lines in one colour each,
// a dark edge under every part. Under 64 px (or with `small`) a simpler drawing with thicker lines.
// x runs right and down, z left and down, y up. Draw parts back to front.
const C={cyan:'#7ff0ff',ice:'#62dcff',mint:'#5ef2c2',green:'#4fe08f',amber:'#ffb36b',gold:'#ffc65c',violet:'#b49cff',pink:'#ff8fc4',coral:'#ff8a7a',warm:'#fff3e0',snow:'#dcf4ff',silver:'#cdd8f2',bronze:'#e08a5c',navy:'#070b1f'};
const K=Math.cos(Math.PI/6),hx=h=>[1,3,5].map(i=>parseInt(h.slice(i,i+2),16));
const mix=(a,b,t)=>'#'+hx(a).map((v,i)=>Math.round(v+(hx(b)[i]-v)*t).toString(16).padStart(2,'0')).join('');
const circle=(r,n=20)=>Array.from({length:n},(_,i)=>[Math.cos(i/n*2*Math.PI)*r,Math.sin(i/n*2*Math.PI)*r]);
const spade=k=>[[0,.55],[.2,.32],[.42,.1],[.46,-.1],[.34,-.25],[.18,-.24],[.06,-.14],[.16,-.45],[-.16,-.45],[-.06,-.14],[-.18,-.24],[-.34,-.25],[-.46,-.1],[-.42,.1],[-.2,.32]].map(p=>p.map(v=>v*k));
const heart=k=>[[0,-.45],[-.4,-.05],[-.45,.18],[-.34,.34],[-.18,.36],[0,.2],[.18,.36],[.34,.34],[.45,.18],[.4,-.05]].map(p=>p.map(v=>v*k));
// a square on the side that looks right
const side=(D,x,z,y,s,f)=>D.poly([[x,y-s,z+s],[x,y+s,z+s],[x,y+s,z-s],[x,y-s,z-s]],f);
// a fish that swims up and to the right: snout, body, fin, tail
const fish=(D,c,t,spots)=>{const b=D.big,f={f:[.95,.5,.72],glow:1};
  D.box(.32,.68,.5-t*.7,.5+t*.7,-.12,.1,c,f);D.box(.26,.74,.5-t,.5+t,.1,.62,c,f);
  D.box(.42,.58,.5+t,.66+t,.2,.5,c,f);D.box(.38,.62,.5-t*.5,.5+t*.5,.62,.84,c,f);D.box(.42,.58,.5-t*1.15,.5+t*1.15,.84,1.06,c,f);
  const e=b?.095:.13;side(D,.74,.22,.5+t*.3,e,C.warm);side(D,.74,.2,.5+t*.3,e*.5,C.navy);
  if(b&&spots)for(const [z,y] of [[.5,.62],[.42,.4],[.56,.36]])side(D,.74,z,y,.04,'#a02848');
  if(b&&!spots)D.poly([[.74,.5-t*.5,.58],[.74,.5-t*.25,.58],[.74,.5-t*.25,.36],[.74,.5-t*.5,.36]],'#d8fff0');};
const DRIP=[.3,.55,.3,.75,.5,.3];

const DRAW={
  // the bear igloo of Home's village as a block head that looks left: ears over its face, the door for a mouth
  home(D){const c='#a8e4ff',b=D.big,f={f:[.58,.42,.26],fill:'#7fb4ee',glow:1};
    D.box(0,1,0,.74,0,1,c,f);
    if(b){for(let i=1;i<6;i++){const u=i/6;D.line([[u,0,1],[u,.74,1],],c,.36,.4);D.line([[1,0,u],[1,.74,u]],c,.36,.4)}for(let j=1;j<5;j++)D.line([[0,.74*j/5,1],[1,.74*j/5,1],[1,.74*j/5,0]],c,.36,.4);D.box(.16,.84,.74,.86,.06,.56,c,f)}
    const e=b?.32:.36,z=b?.66:.6,h=e*.9;for(const x of [0,1-e]){D.box(x,x+e,.74,.74+h,z,z+.28,c,f);const m=b?.07:.09;D.quad([x+m,x+e-m],[.74+(b?.04:.06),.74+h-m],z+.28,'#e0559f')}
    D.lamp(b?[.33,.67]:[.31,.69],[0,.32],1,C.gold);
    const p=b?.06:.085;for(const u of [.19,.81])D.quad([u-p,u+p],[.4,.4+p*2.5],1,C.warm);
    D.quad([.41,.59],[.4,.52],1,C.coral);
    if(b)for(const u of [.14,.86])D.quad([u-.07,u+.07],[.2,.29],1,'#a8518f');},
  // a big die: the most playable thing that is already a cube
  games(D){const c=C.pink;D.box(0,1,0,1,0,1,c,{f:[.52,.36,.2],glow:1});
    const p=D.big?.115:.13,dot=(f,u,v)=>D.poly([[-p,-p],[p,-p],[p,p],[-p,p]].map(([a,b])=>f(u+a,v+b)),C.warm);
    dot((u,v)=>[u,1,v],.5,.5);
    for(const [u,v] of [[.25,.75],[.5,.5],[.75,.25]])dot((u,v)=>[u,v,1],u,v);
    for(const [u,v] of [[.27,.27],[.73,.73]])dot((u,v)=>[1,v,1-u],u,v);},
  // the same block as before, with its frost and a square pickaxe
  minecraft(D){const c=C.mint,b=D.big;D.block(b?.62:.6,c,C.snow);
    const h=b?.62:.6;
    // pickaxe: handle straight up out of the block, a stepped head
    const s=b?.07:.085;D.box(.5-s,.5+s,h,h+.62,.5-s,.5+s,C.amber,{f:[.8,.55,.4]});
    const y=h+.6,t=.17;D.box(.5-.09,.5+.09,y-.16,y+.02,.02,.2,C.cyan,{f:[.7,.5,.35]});D.box(.5-.09,.5+.09,y,y+t,.16,.84,C.cyan,{f:[.7,.5,.35]});D.box(.5-.09,.5+.09,y-.16,y+.02,.8,.98,C.cyan,{f:[.7,.5,.35]});},
  mods(D){const c=C.coral,b=D.big;D.box(0,1,0,.44,.18,.82,c,{f:[.5,.36,.2],glow:1});D.box(-.03,1.03,.44,.6,.15,.85,c,{f:[.6,.45,.25]});
    D.box(.4,.6,.32,.54,.85,.9,C.gold,{lit:1});
    const s=.07;D.box(.24,.24+2*s,.6,.84,.5-s,.5+s,C.silver,{f:[.7,.5,.35]});D.box(.76-2*s,.76,.6,.84,.5-s,.5+s,C.silver,{f:[.7,.5,.35]});D.box(.24,.76,.8,.8+2*s,.5-s,.5+s,C.silver,{f:[.7,.5,.35]});},
  files(D){const c=C.amber,v=C.violet;D.box(0,1,0,.8,0,1,c,{f:[.42,.28,.16],glow:1});
    const a=.4,b=.6;D.poly([[a,.8,0],[b,.8,0],[b,.8,1],[a,.8,1]],mix(C.navy,v,.95));D.poly([[a,.8,1],[b,.8,1],[b,0,1],[a,0,1]],mix(C.navy,v,.8));
    if(D.big){D.quad([.08,.28],[.1,.24],1,C.warm);}
    D.edges(0,1,0,.8,0,1,c);
    if(D.big){D.box(.14,.4,.8,1.0,.4,.6,v,{f:[.7,.5,.34]});D.box(.4,.6,.8,.93,.4,.6,v,{lit:1});D.box(.6,.86,.8,1.0,.4,.6,v,{f:[.7,.5,.34]});}
    else D.box(.34,.66,.8,1,.34,.66,v,{f:[.8,.6,.45]});},
  movies(D){const c=C.pink,b=D.big,n=b?5:3;D.box(.08,.92,0,.84,.08,.92,c,{f:[.4,.3,.18],glow:1});
    for(let i=0;i<n;i++)if(i%2==(b?0:1)){const a=.08+.84*i/n,e=.08+.84*(i+1)/n;D.poly([[a,.84,.92],[e,.84,.92],[e,0,.92],[a,0,.92]],mix(C.navy,b?c:C.warm,b?.78:.9));D.poly([[.92,.84,a],[.92,.84,e],[.92,0,e],[.92,0,a]],mix(C.navy,b?c:C.warm,b?.5:.6));}
    D.edges(.08,.92,0,.84,.08,.92,c);
    const p=(x,y,z,s=.3)=>D.box(x,x+s,y,y+s*.85,z,z+s,mix(C.warm,C.gold,.25),{f:[.95,.75,.55]});
    if(b){p(.12,.84,.12);p(.45,.84,.1);p(.1,.84,.46);p(.6,.84,.4);p(.36,.84,.6);p(.36,1.09,.32,.3);p(.66,.84,.68,.22);}
    else{p(.1,.84,.1,.4);p(.5,.84,.1,.4);p(.1,.84,.5,.4);p(.5,.84,.5,.4);p(.3,1.16,.3,.4);}},
  igloo21(D){const c=C.mint,b=D.big;D.slab(b?.4:.24,c);
    if(b){D.words(.5,.2,1,'21',50,C.warm);D.card(.27,.4,.62,'A',spade,0,.4,.58);D.card(.68,.4,.3,'K',heart,1,.4,.58);}
    else{D.card(.24,.24,.62,'',spade,0,.5,.78);D.card(.72,.24,.4,'',heart,1,.5,.78);}},
  // the shared pot: everybody's chips in one gold heap, the cards behind it
  pot(D){const c=C.coral,b=D.big,h=b?.4:.24;D.slab(h,c);if(b){D.words(.5,.2,1,'21',50,C.warm);
      D.card(.22,h,.36,'A',spade,0,.38,.58);D.card(.6,h,.12,'K',heart,1,.38,.58);
      D.stack(.44,h,.62,4,C.gold);D.stack(.82,h,.4,3,C.violet);D.stack(.24,h,.86,2,C.cyan);D.stack(.56,h,.87,2,C.gold);D.stack(.84,h,.76,1,C.mint);}
    else{D.card(.3,h,.2,'',spade,0,.5,.78);D.stack(.72,h,.3,3,C.cyan,.17,.16);D.stack(.36,h,.66,2,C.gold,.17,.16);D.stack(.74,h,.72,1,C.gold,.17,.16);}},
  holdem(D){const c=C.violet,b=D.big,h=b?.4:.24;D.slab(h,c);
    if(b){D.shape(.5,.2,1,spade(.32),C.warm);D.stack(.24,h,.3,4,C.cyan);D.stack(.52,h,.22,6,C.gold);D.stack(.2,h,.62,2,C.coral);
      D.back(.54,h,.74,.27,.42);D.back(.84,h,.74,.27,.42);}
    else{D.back(.72,h,.3,.46,.74);D.stack(.3,h,.7,3,C.gold,.2,.18);}},
  // an upright board: igloo blocks for pegs, a gold chip on its way down, the slots at its foot
  plinko(D){const c=C.ice,b=D.big;D.box(-.06,1.06,0,.1,.42,.86,c,{f:[.6,.42,.26],glow:1});D.box(0,1,.1,1.3,.5,.66,c,{f:[.6,.16,.26],glow:1});
    const n=b?5:3,S=b?[C.gold,C.violet,C.mint,C.violet,C.gold]:[C.gold,C.mint,C.gold];for(let i=0;i<n;i++)D.quad([(i+.1)/n,(i+.9)/n],[.14,b?.28:.34],.66,S[i]);
    const p=b?.05:.085,peg=(u,v)=>D.box(u-p,u+p,v-p,v+p,.66,.66+p,C.snow,{f:[.98,.85,.5],fill:'#d4eeff',k:.5});
    if(b){for(const u of [.14,.38,.62,.86])peg(u,.46);for(const u of [.26,.5,.74])peg(u,.7);for(const u of [.38,.62])peg(u,.94);D.part('drop',()=>D.box(.71,.93,1,1.22,.68,.76,C.gold,{lit:1}));}
    else{for(const u of [.22,.78])peg(u,.56);peg(.36,.98);D.box(.56,.88,.84,1.16,.68,.78,C.gold,{lit:1});}},
  // the stall: a counter, posts, and a stepped awning in stripes with snow on it
  market(D){const c=C.mint,b=D.big,w=C.amber;
    D.box(.06,.16,.0,.98,.06,.16,w,{f:[.6,.45,.3]});
    D.poly([[.1,.98,.1],[.95,.98,.1],[.95,.3,.1],[.1,.3,.1]],mix(C.navy,C.gold,b?.3:.4));
    D.box(0,1,0,.34,.2,1,w,{f:[.6,.36,.2],glow:1});
    if(b){for(const u of [.25,.5,.75])D.line([[u,.34,1],[u,0,1]],w,.45,.45);
      D.box(.12,.3,.34,.52,.62,.8,C.violet,{f:[.9,.7,.5]});D.box(.4,.58,.34,.48,.62,.8,C.pink,{f:[.9,.7,.5]});D.box(.68,.86,.34,.56,.62,.8,C.cyan,{f:[.9,.7,.5]});}
    else D.box(.34,.66,.34,.56,.6,.9,C.pink,{f:[1,.8,.6]});
    const p=b?.05:.06;D.box(0,2*p,.34,1,1-2*p,1,w,{f:[.7,.5,.35]});D.box(1-2*p,1,.34,1,1-2*p,1,w,{f:[.7,.5,.35]});
    const n=b?5:3,X0=-.08,X1=1.08,roof=(z0,z1,y0,y1)=>{D.box(X0,X1,y0,y1,z0,z1,c,{f:[.5,.4,.24]});for(let i=0;i<n;i++)if(i%2==0){const a=X0+(X1-X0)*i/n,e=X0+(X1-X0)*(i+1)/n;D.poly([[a,y1,z0],[e,y1,z0],[e,y1,z1],[a,y1,z1]],mix(C.navy,C.warm,.95));D.poly([[a,y1,z1],[e,y1,z1],[e,y0,z1],[a,y0,z1]],mix(C.navy,C.warm,.8));}D.edges(X0,X1,y0,y1,z0,z1,c)};
    if(b){roof(0,1.1,.98,1.09);roof(0,.6,1.09,1.2);}else{roof(0,1.1,.9,1.1);}},
  pantry(D){const b=D.big,g=C.cyan;D.under(.06,.94,0,.86,.06,.94);D.poly([[.06,0,.06],[.94,0,.06],[.94,0,.94],[.06,0,.94]],mix(C.navy,g,.25));
    const s=.34,q=(x,y,z,c)=>D.box(x,x+s,y,y+s*.85,z,z+s,c,{f:[.95,.75,.52],k:.8});
    q(.13,.03,.13,C.violet);q(.53,.03,.13,C.gold);q(.13,.03,.53,C.mint);q(.53,.03,.53,C.coral);if(b){q(.2,.32,.5,C.gold);q(.5,.32,.2,C.pink);}
    D.glass(.06,.94,0,.86,.06,.94,g);
    D.box(.0,1,.86,1.04,0,1,C.amber,{f:[.62,.45,.26],glow:1});D.box(.34,.66,1.04,1.18,.34,.66,C.amber,{f:[.7,.5,.3]});},
  // the treats
  sardine(D){fish(D,C.mint,.19,0)},
  salmon(D){fish(D,'#ff7f8c',.32,1)},
  jelly(D){const v=C.violet,g=C.mint,b=D.big,f={f:[.95,.8,.5],glow:1},l={f:[.9,.7,.45]};
    for(const [x,z,c] of [[.12,.12,v],[.66,.12,g],[.12,.66,g],[.66,.66,v]]){D.box(x,x+.2,.18,.45,z,z+.2,c,l);D.box(x+.05,x+.25,0,.18,z+.05,z+.25,c,l);}
    D.box(0,1,.45,1.02,0,1,v,f);D.box(.14,.86,1.02,1.2,.14,.86,v,f);
    const e=b?.09:.12;for(const u of [.28,.72]){D.quad([u-e,u+e],[.74-e,.74+e],1,C.warm);D.quad([u-e*.1,u+e*.7],[.74-e*.5,.74+e*.3],1,C.navy);}},
  // ---- Settings and tools ----
  // a snow globe with corners
  look(D){const b=D.big,v=C.violet;D.box(0,1,0,.22,0,1,v,{f:[.6,.42,.24],glow:1});D.under(.08,.92,.22,.98,.08,.92);D.poly([[.08,.22,.08],[.92,.22,.08],[.92,.22,.92],[.08,.22,.92]],mix(C.navy,C.snow,.85));
    D.box(.24,.76,.22,.5,.24,.76,C.snow,{f:[.92,.7,.4],fill:'#bfe6ff'});D.box(.36,.64,.5,.64,.36,.64,C.snow,{f:[.92,.7,.4],fill:'#bfe6ff'});D.lamp([.4,.6],[.22,.4],.76,C.gold);
    if(b)for(const [u,y] of [[.2,.8],[.45,.88],[.7,.76],[.85,.6],[.18,.56]])D.quad([u-.025,u+.025],[y,y+.05],.8,C.warm);
    D.glass(.08,.92,.22,.98,.08,.92,C.cyan);},
  // a gate you walk through
  open(D){const c=C.cyan,f={f:[.75,.5,.28],fill:C.ice,glow:1};D.box(-.02,.26,0,.86,.36,.64,c,f);D.box(.74,1.02,0,.86,.36,.64,c,f);D.box(-.1,1.1,.86,1.08,.3,.7,C.snow,{f:[.95,.7,.42],fill:'#bfe6ff'});D.box(.38,.62,.6,.86,.4,.6,C.gold,{lit:1});},
  // the long table, two mugs and a pot on it
  friends(D){const c=C.amber,b=D.big,f={f:[.62,.42,.24]};for(const [x,z] of [[.02,.2],[.84,.2],[.02,.68],[.84,.68]])D.box(x,x+.14,0,.42,z,z+.14,c,f);D.box(-.06,1.06,.42,.58,.14,.88,c,{f:[.62,.42,.24],glow:1});
    const s=b?.2:.25,m=(x,z,k,h=.24)=>D.box(x,x+s,.58,.58+h,z,z+s,k,{f:[.95,.72,.48]});m(.04,.24,C.pink);m(.4,.36,C.mint,.36);m(.74,.24,C.violet);m(.62-(b?0:.02),.6,C.cyan);m(.12,.6,C.gold);},
  // a screen with a face of its own
  pc(D){const c=C.cyan,b=D.big;D.box(.2,.8,0,.1,.2,.8,C.silver,{f:[.7,.5,.3]});D.box(.42,.58,.1,.34,.4,.56,C.silver,{f:[.7,.5,.3]});D.box(-.08,1.08,.34,1.08,.36,.62,C.silver,{f:[.6,.3,.26],glow:1});
    D.quad([.0,1.0],[.43,.99],.62,mix(C.navy,C.ice,.42));const p=b?.05:.07;for(const u of [.3,.7])D.quad([u-p,u+p],[.66,.66+p*2.6],.62,C.warm);D.quad([.42,.58],[.54,.54+p*1.3],.62,C.warm);},
  // an arrow on a block: up for a new Banada, down for a download
  updates(D){D.box(0,1,0,.96,0,1,C.mint,{f:[.6,.32,.18],glow:1});D.arrow(1)},
  downloads(D){D.box(0,1,0,.96,0,1,C.violet,{f:[.6,.36,.2],glow:1});D.arrow(0)},
  help(D){const c=C.violet,b=D.big;D.box(.4,.6,0,.5,.4,.6,C.amber,{f:[.7,.5,.32]});D.box(.1,.9,.5,1.06,.02,.98,c,{f:[.62,.46,.28],glow:1});D.quad([.26,.74],[.8,.8+(b?.07:.1)],.98,C.navy);if(b)D.quad([.44,.56],[.62,.7],.98,C.warm);
    const t=b?.06:.09;D.box(.9,.9+t,.78,1.3,.4,.4+t,C.gold,{lit:1});D.box(.9,.9+t,1.12,1.34,.4-.24,.4+t,C.gold,{lit:1});},
  // a square fire
  credits(D){const b=D.big,w=C.amber,f={f:[.6,.42,.26]};D.box(-.05,1.05,0,.2,.12,.32,w,f);D.box(.14,.34,.0,.2,.32,1.05,w,f);D.box(.66,.86,.0,.2,.32,1.05,w,f);
    const e=C.coral;D.box(.22,.78,.2,.52,.28,.78,'#ff9a5c',{lit:1});D.box(.32,.7,.52,.8,.32,.68,C.gold,{lit:1});D.box(.4,.58,.8,1.04,.4,.58,'#ffe9a8',{lit:1});if(b){D.box(.8,.9,.72,.82,.3,.4,C.gold,{lit:1});D.box(.1,.18,.8,.88,.7,.78,C.gold,{lit:1});}},
  // the spyglass, on its post
  check(D){const b=D.big,s=C.amber,f=[.68,.48,.28];D.box(.22,.78,0,.12,.22,.78,s,{f});D.box(.42,.58,.12,.5,.42,.58,s,{f});
    D.box(.38,.62,.52,.76,-.28,.1,s,{f});D.box(.33,.67,.47,.81,.1,.56,C.violet,{f:[.7,.5,.3],glow:1});D.box(.27,.73,.41,.87,.56,1.0,s,{f,glow:1});D.quad([.35,.65],[.49,.79],1.0,C.cyan);if(b)D.quad([.4,.48],[.66,.74],1,'#ffffff');},
  // a stack of drives
  disk(D){const b=D.big,n=b?3:2,h=b?.3:.42;for(let i=0;i<n;i++){const y=i*(h+.03);D.box(0,1,y,y+h,0,1,C.cyan,{f:[.6,.36,.2],fill:C.ice,glow:1});D.quad([.1,.24],[y+h*.32,y+h*.68],1,i==n-1?C.mint:C.gold);if(b)D.line([[.4,y+h/2,1],[.86,y+h/2,1]],C.cyan,.7,.8);}},
  // a box of switches
  winutil(D){const b=D.big,c=C.amber;D.box(0,1,0,.92,0,1,c,{f:[.5,.34,.2],glow:1});const us=b?[[.2,.62],[.5,.28],[.8,.5]]:[[.28,.6],[.72,.26]],w=b?.028:.045,k=b?.09:.13;
    for(const [u,v] of us){D.quad([u-w,u+w],[.14,.78],1,mix(C.navy,c,.85));D.quad([u-k,u+k],[v-.06,v+.1],1,C.warm);}
    for(const [u,v] of us.slice(0,2)){const p=(a,e)=>[1,e,1-a];D.poly([p(u-w,.14),p(u+w,.14),p(u+w,.78),p(u-w,.78)],mix(C.navy,c,.5));D.poly([p(u-k,.84-v),p(u+k,.84-v),p(u+k,1-v),p(u-k,1-v)],mix(C.navy,C.warm,.7));}},
  // a clock with corners
  hours(D){const b=D.big,c=C.gold;D.box(0,1,.1,1.1,0,1,c,{f:[.55,.34,.2],glow:1});D.quad([.12,.88],[.22,.98],1,mix(C.navy,C.warm,.95));const w=b?.035:.055;D.quad([.5-w,.5+w],[.6-w,.88],1,C.navy);D.quad([.5-w,.74],[.6-w,.6+w],1,C.navy);
    D.box(.1,.26,1.1,1.22,.42,.58,c,{f:[.8,.6,.4]});D.box(.74,.9,1.1,1.22,.42,.58,c,{f:[.8,.6,.4]});},
  // the sled with a parcel on it
  send(D){const r=C.coral,b=D.big,f=[.7,.5,.3];D.box(-.1,1.1,0,.1,.16,.28,C.silver,{f});D.box(-.1,1.1,0,.1,.76,.88,C.silver,{f});for(const x of [.1,.8]){D.box(x,x+.1,.1,.26,.17,.27,C.silver,{f});D.box(x,x+.1,.1,.26,.77,.87,C.silver,{f});}
    D.box(-.04,1.04,.26,.38,.08,.96,r,{f:[.7,.5,.3],glow:1});D.box(.2,.8,.38,.88,.22,.82,C.amber,{f:[.5,.36,.2]});D.poly([[.42,.88,.22],[.58,.88,.22],[.58,.88,.82],[.42,.88,.82]],C.violet);D.poly([[.42,.88,.82],[.58,.88,.82],[.58,.38,.82],[.42,.38,.82]],mix(C.navy,C.violet,.8));D.edges(.2,.8,.38,.88,.22,.82,C.amber);},
  trophy(D,c=C.gold,art){const b=D.big;
    D.box(.14,.86,0,.16,.14,.86,c,{f:[.6,.42,.24],glow:1});if(b)D.box(.26,.74,.16,.28,.26,.74,c,{f:[.6,.42,.24]});D.box(.42,.58,b?.28:.16,.5,.42,.58,c,{f:[.6,.45,.3]});
    // handles, out to the left and the right of the picture
    for(const q of [0,1])D.tube([[-.04,1.06],[.17,1.06],[.17,.72],[-.04,.72]].map(([d,y])=>q?[.16-d,y,.84+d]:[.84+d,y,.16-d]),c);
    D.box(.3,.7,.46,.6,.3,.7,c,{f:[.6,.45,.26]});D.box(.16,.84,.6,1.2,.16,.84,c,{f:[.3,.5,.28],glow:1});
    D.poly([[.26,1.2,.26],[.74,1.2,.26],[.74,1.2,.74],[.26,1.2,.74]],mix(C.navy,c,.12));D.line([[.26,1.2,.26],[.74,1.2,.26],[.74,1.2,.74],[.26,1.2,.74]],c,.7,1,1);
    const m=EMBLEM[art];
    if(m&&b){const p=.48/m.length;m.forEach((r,j)=>[...r].forEach((ch,i)=>{if(ch=='#')D.quad([.26+i*p,.26+(i+1)*p+.004],[1.14-(j+1)*p,1.14-j*p+.004],.84,C.warm)}))}
    else{const st=b?.13:.17;D.poly([[-st,0],[0,-st],[st,0],[0,st]].map(([u,v])=>[.5+u,.9+v,.84]),C.warm);}},
};
// what is on each game's cup, in squares
const EMBLEM={
  cards:['..#..','.###.','#####','#.#.#','..#..'],dice:['##.##','##.##','.....','##.##','##.##'],chess:['#.#.#','#####','.###.','.###.','#####'],
  fleet:['..#..','..##.','..#..','#####','.###.'],draw:['...##','..###','.###.','###..','##...'],fourinarow:['....#','...#.','..#..','.#...','#....'],
  board:['..#..','.###.','#####','.#.#.','.###.'],plinko:['..#..','.....','.#.#.','.....','#.#.#']};
const METAL={gold:C.gold,silver:C.silver,bronze:C.bronze};
for(const m in METAL)for(const g of ['cup',...Object.keys(EMBLEM)])DRAW[`trophy-${g}-${m}`]=D=>DRAW.trophy(D,METAL[m],g);

let uid=0;
// Pieces that can move are drawn through `D.part`. `only`: 'base' is the icon without them, a number one piece alone.
function icon(name,px,small=0,only=null,kinds=[]){
  const at=small||px,big=at>=64,w=big?5:256/at*1.35,edge=big?w+10:w+256/at*1.5,pad=big?14:edge/2+1;
  let part=null,on=null,count=0;
  const skip=()=>on!==null&&!(on==='base'?part===null:part===on);
  let s=100,ox=0,oy=0,bb=[1e9,1e9,-1e9,-1e9],seg=[],under='',lit='',hot='';
  const P=(x,y,z)=>{const p=[ox+(x-z)*K*s,oy+((x+z)/2-y)*s];bb=[Math.min(bb[0],p[0]),Math.min(bb[1],p[1]),Math.max(bb[2],p[0]),Math.max(bb[3],p[1])];return p};
  const pt=a=>a.map(p=>P(...p).map(v=>v.toFixed(2)).join()).join(' ');
  const line=(a,c,k=1,o=1,close=0)=>{if(skip())return'';const t=`<poly${close?'gon':'line'} points="${pt(a)}" fill="none" stroke="${c}" stroke-width="${(w*k).toFixed(2)}"${o<1?` stroke-opacity="${o}"`:''} stroke-linejoin="round" stroke-linecap="round"/>`;seg.push(t);return t};
  const poly=(a,f,o=1)=>{if(skip())return'';const t=`<polygon points="${pt(a)}" fill="${f}"${o<1?` fill-opacity="${o}"`:''}/>`;seg.push(t);return t};
  const faces=(x0,x1,y0,y1,z0,z1)=>[[[x0,y1,z0],[x1,y1,z0],[x1,y1,z1],[x0,y1,z1]],[[x0,y1,z1],[x1,y1,z1],[x1,y0,z1],[x0,y0,z1]],[[x1,y1,z1],[x1,y1,z0],[x1,y0,z0],[x1,y0,z1]]];
  const D={big,poly,line,
    part(kind,draw){const was=part;part=count++;kinds[part]=kind;draw();part=was},
    under(x0,x1,y0,y1,z0,z1){if(skip())return;under+=`<polygon points="${pt([[x0,y1,z1],[x0,y1,z0],[x1,y1,z0],[x1,y0,z0],[x1,y0,z1],[x0,y0,z1]])}" fill="${C.navy}" stroke="${C.navy}" stroke-width="${edge.toFixed(1)}" stroke-linejoin="round"/>`},
    edges(x0,x1,y0,y1,z0,z1,c,k=1,glow){faces(x0,x1,y0,y1,z0,z1).forEach(q=>{const t=line(q,c,k,1,1);if(glow)lit+=t})},
    box(x0,x1,y0,y1,z0,z1,c,o={}){D.under(x0,x1,y0,y1,z0,z1);faces(x0,x1,y0,y1,z0,z1).forEach((q,i)=>{const t=poly(q,mix(C.navy,o.fill||c,o.lit?[1,.9,.7][i]:(o.f||[.3,.19,.11])[i]));if(o.lit)hot+=t});D.edges(x0,x1,y0,y1,z0,z1,c,(o.k||1)*(big?.85:1),o.glow)},
    joint(x0,x1,y0,y1,z0,z1,n,c,left){const h=(y1-y0)/n;for(let j=0;j<n;j++){if(j){line([[x1,y0+h*j,z1],[x1,y0+h*j,z0]],c,.45,.6)}const m=4;for(let i=1;i<m;i++){const u=(i+(j%2?.0:-.5))/m;if(u>0)line([[x1,y0+h*j,z1+(z0-z1)*u],[x1,y0+h*(j+1),z1+(z0-z1)*u]],c,.45,.6)}}},
    quad(u,v,z,f){poly([[u[0],v[0],z],[u[1],v[0],z],[u[1],v[1],z],[u[0],v[1],z]],f)},
    lamp(u,v,z,c){const q=[[u[0],v[0],z],[u[0],v[1],z],[u[1],v[1],z],[u[1],v[0],z]];hot+=poly(q,c);line(q,mix(c,'#ffffff',.55),.7,1,1)},
    slab(h,c){D.box(0,1,0,h,0,1,c,{glow:1});if(big){for(let i=1;i<5;i++){line([[i/5,h,0],[i/5,h,1]],c,.34,.28);line([[0,h,i/5],[1,h,i/5]],c,.34,.28);line([[1,0,i/5],[1,h,i/5]],c,.34,.28)}}},
    // a block with frost running down its sides
    block(h,c,snow){D.box(0,1,0,h,0,1,c,{f:[.8,.2,.12],glow:1});poly(faces(0,1,0,h,0,1)[0],mix(C.navy,snow,.85));
      const d=big?DRIP.map(v=>v*.62):[.3,.5,.3];for(const f of [(u,v)=>[u,h*(1-v),1],(u,v)=>[1,h*(1-v),1-u]]){const p=[f(0,0)];d.forEach((v,i)=>{p.push(f(i/d.length,v),f((i+1)/d.length,v))});p.push(f(1,0));poly(p,mix(C.navy,snow,f(0,0)[0]?.45:.65));}
      D.edges(0,1,0,h,0,1,c);},
    // a stepped arrow on the side that looks at you, up or down
    arrow(up){const p=[[.4,0],[.4,.36],[.16,.36],[.16,.5],[.28,.5],[.28,.61],[.4,.61],[.4,.72]],q=[...p,...p.map(([u,v])=>[1-u,v]).reverse()].map(([u,v])=>[u,up?.12+v:.84-v,1]);hot+=poly(q,C.warm)},
    // a bent pipe
    tube(a,c){const k=big?3.6:2.6;under+=`<polyline points="${pt(a)}" fill="none" stroke="${C.navy}" stroke-width="${(w*k+edge-w).toFixed(1)}" stroke-linejoin="round" stroke-linecap="round"/>`;line(a,c,k);line(a,mix(C.navy,c,.5),k-2)},
    words(x,y,z,t,size,f){if(skip())return;const[a,b]=P(x,y,z);seg.push(`<text transform="matrix(${K} .5 0 1 ${a.toFixed(1)} ${b.toFixed(1)})" text-anchor="middle" dy=".36em" font-family="DM Mono" font-weight="500" font-size="${(size/100*s*.62).toFixed(1)}" fill="${f}">${t}</text>`)},
    shape(x,y,z,p,f){poly(p.map(([u,v])=>[x+u,y+v,z]),f)},
    card(x,y,z,rank,suit,red,cw,ch){D.part('card',()=>{const ink=red?'#e0304f':C.navy,d=.05;D.under(x-cw/2,x+cw/2,y,y+ch,z-d,z);faces(x-cw/2,x+cw/2,y,y+ch,z-d,z).forEach((q,i)=>poly(q,mix(C.navy,C.warm,[1,.94,.6][i])));D.edges(x-cw/2,x+cw/2,y,y+ch,z-d,z,C.warm,.7);
      if(rank){D.words(x-.07,y+ch-.15,z,rank,40,ink);D.shape(x+.04,y+.18,z,suit(.26),ink)}else D.shape(x,y+ch/2,z,suit(cw*.9),ink)})},
    back(x,y,z,cw,ch){D.part('card',()=>{const d=.05;D.box(x-cw/2,x+cw/2,y,y+ch,z-d,z,C.pink,{f:[.7,.42,.25]});D.shape(x,y+ch/2,z,[[0,ch*.28],[cw*.26,0],[0,-ch*.28],[-cw*.26,0]],mix(C.pink,'#ffffff',.6))})},
    stack(x,y,z,n,c,r=.115,h=.085){D.part('stack',()=>{for(let i=0;i<n;i++)D.box(x-r,x+r,y+i*h,y+(i+1)*h-.006,z-r,z+r,c,{f:[.65,.45,.28],k:.75})})},
    glass(x0,x1,y0,y1,z0,z1,c){const f=faces(x0,x1,y0,y1,z0,z1);poly(f[1],c,.16);poly(f[2],c,.1);D.edges(x0,x1,y0,y1,z0,z1,c,1,1);if(big)line([[x0+.1,y1-.12,z1],[x0+.1,y0+.35,z1]],'#ffffff',1.1,.75)},
  };
  const go=()=>{seg=[];under=lit=hot='';count=0;bb=[1e9,1e9,-1e9,-1e9];DRAW[name](D)};
  go();const[a,b,c,d]=bb,k=Math.min((256-2*pad)/(c-a),(256-2*pad)/(d-b));s*=k;ox=128-(a+c)/2*k;oy=128-(b+d)/2*k;go();
  if(only!==null){on=only;go()}
  const id='n'+uid++;
  return `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 256 256" width="${px}" height="${px}">${big?`<defs><filter id="${id}" x="-30%" y="-30%" width="160%" height="160%"><feGaussianBlur stdDeviation="6"/></filter></defs>`:''}${under}${big?`<g filter="url(#${id})" opacity=".55">${lit}</g>`:''}${seg.join('')}${big&&hot?`<g filter="url(#${id})" opacity=".45">${hot}</g>`:''}</svg>`;
}
if(typeof module!='undefined')module.exports={icon,DRAW};
