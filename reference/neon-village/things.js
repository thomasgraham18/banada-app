// What stands on Home, in neon blocks. Every thing gives draw(g,P,w) and the points that must fit in its picture.
// Units: one block is 1. The camera looks down as Home's ground does.
Object.assign(HEX,{ice:'#a9e4ff',wood:'#e0925a',snow:'#f2f7ff',gold:'#ffd166',fire:'#ff7a4d',night:'#1b2a66'});
const GLOWS={cyan:'cyan',amber:'amber',violet:'violet',mint:'mint'};
const cam=(turn,up=20,far=70)=>(f,cx,cy)=>{const a=up*Math.PI/180;return camera({eye:[Math.sin(turn)*far*Math.cos(a),far*Math.sin(a)+2,Math.cos(turn)*far*Math.cos(a)],look:[0,2,0],f,cx,cy})};
const poly=(g,p,fill,a=1)=>{g.beginPath();p.forEach((q,i)=>g[i?'lineTo':'moveTo'](q[0],q[1]));g.closePath();if(fill){g.fillStyle=css(rgb(HEX[fill]??fill),a);g.fill()}};
const neon=(g,p,c,w,a=1,close=false,glow=1)=>{const s=(wd,al)=>{g.beginPath();p.forEach((q,i)=>g[i?'lineTo':'moveTo'](q[0],q[1]));if(close)g.closePath();g.lineWidth=wd;g.strokeStyle=css(rgb(HEX[c]??c),al);g.lineJoin=g.lineCap='round';g.stroke()};if(glow){s(w*5,.07*a*glow);s(w*2.6,.13*a*glow)}s(w,a)};
const halo=(g,q,r,c,a)=>{const G=g.createRadialGradient(q[0],q[1],0,q[0],q[1],r),k=rgb(HEX[c]??c);G.addColorStop(0,css(k,a));G.addColorStop(.5,css(k,a*.35));G.addColorStop(1,css(k,0));g.save();g.globalCompositeOperation='source-atop';g.fillStyle=G;g.fillRect(q[0]-r,q[1]-r,2*r,2*r);g.restore()};
const pts=(...sets)=>sets.flatMap(s=>[...s.m.values()].flatMap(b=>[0,1,2,3,4,5,6,7].map(i=>[s.at[0]+(b.x+(i&1))*s.s,s.at[1]+(b.y+(i>>1&1))*s.s,s.at[2]+(b.z+(i>>2))*s.s])));
const blocks=(B,o={})=>({turn:.42,pts:pts(B),draw(g,P,w){paint(g,P,[B],{w,grid:.3,...o});o.after?.(g,P,w)},...o.over});
const box=(B,x,y,z,a,b,c,col,o={})=>{for(let i=0;i<a;i++)for(let j=0;j<b;j++)for(let k=0;k<c;k++)B.put(x+i,y+j,z+k,col,o);return B};
const centred=(w,d,s=1)=>new Blocks(s,[-w*s/2,0,-d*s/2]);
const quad=(P,x,y,z,w,h)=>[[x,y,z],[x+w,y,z],[x+w,y+h,z],[x,y+h,z]].map(P);

// ---- Igloos: a stepped dome of small snow blocks. `bear`: the player's own
function stacked({c='snow',bear=false,lit=true,asleep=false}){
  const W=bear?13:7,D=bear?11:7,H=bear?8:4,B=centred(W,D),dim=lit||bear?{}:{lum:.75};
  const inset=bear?[0,0,0,0,0,1,3,4]:[0,0,1,2];
  for(let y=0;y<H;y++){const n=inset[y];for(let x=n;x<W-n;x++)for(let z=n;z<D-n;z++){const ex=Math.min(x-n,W-1-n-x),ez=Math.min(z-n,D-1-n-z);if(ex+ez<1)continue;B.put(x,y,z,c,{fill:1.55,...dim})}}
  const m=(W-1)/2,front=D;
  // The way in: a porch, with the light on inside
  const pw=bear?5:3,ph=bear?4:3;box(B,m-(pw-1)/2,0,front,pw,ph,1,c,{fill:1.7,...dim});
  for(let y=0;y<ph-1;y++)for(let x=1;x<pw-1;x++)Object.assign(B.get(m-(pw-1)/2+x,y,front),lit&&!asleep?{c:'amber',lit:y?'amber':'gold'}:{c:lit?c:c,lit:'#0a1030'});
  let after;
  if(bear){
    for(const s of[0,W-4]){box(B,s,5,6,4,3,2,c,{fill:1.9});box(B,s+1,8,6,2,1,2,c,{fill:1.9});for(const i of[1,2])for(const j of[6,7])Object.assign(B.get(s+i,j,7),{c:'pink',lit:'pink',litA:.5})}
    after=(g,P,w)=>{const z=D/2+.02,e=(x,y,a,b,col,al)=>{const q=quad(P,x,y,z,a,b);poly(g,q,col,al)};
      if(asleep)for(const s of[-1,1])neon(g,quad(P,s*4-1,3.4,z,2,0).slice(0,2),'warm',w*2.6);
      else for(const s of[-1,1]){e(s*4-.5,3,1,2,'warm',1);const q=P([s*4,4,z]);halo(g,q,w*9,'warm',.35)}
      for(const s of[-1,1])e(s*4.6-.5,1.6,1,1,'pink',.55);
      const n=quad(P,-1,3,D/2+1.02,2,1);poly(g,n,'coral',.95)};
  }
  return blocks(B,{...(bear?{base:[16,34,86],grid:.34}:{}),after(g,P,w){if(lit&&!asleep)halo(g,P([0,1,D/2+1]),w*(bear?26:17),'amber',.4);after?.(g,P,w)},over:{turn:bear?.3:.42}});
}

// ---- What else stands there
const spruce=(lights=false)=>{const W=lights?13:9,B=centred(W,W),m=(W-1)/2,r=rng(3);
  const tiers=lights?[[6,2],[5,2],[4.4,1],[5,2],[4,2],[3.2,1],[4,2],[3,2],[2,1],[2.6,2],[1.4,1],[0,1]]:[[4,2],[3,2],[3,1],[2,2],[1,2],[0,1]];
  let y=lights?3:2;box(B,m-1*(lights?1:0),0,m-1*(lights?1:0),lights?3:1,y,lights?3:1,'wood',{fill:1.4});
  for(const[rad,h]of tiers){for(let j=0;j<h;j++){for(let x=0;x<W;x++)for(let z=0;z<W;z++){const a=Math.abs(x-m),b=Math.abs(z-m);if(Math.max(a,b)>rad+.01||a+b>rad*1.72+.3)continue;B.put(x,y,z,'mint',{fill:1.45})}y++}}
  const set=[];if(lights){const cs=['amber','cyan','pink','gold','violet'];let i=0;for(const b of[...B.m.values()]){if(b.c!=='mint')continue;const side=!B.get(b.x,b.y,b.z+1)||!B.get(b.x+1,b.y,b.z);if(side&&r()<.13){const k=cs[i++%5];b.lit=k;b.litA=.95}}}
  const top=y;if(lights)['.1.1.','.111.','11111','.111.','..1..'].forEach((row,yy)=>{for(let x=-2;x<3;x++)if(row[x+2]==='1')B.put(m+x,top+yy,m,'gold',{fill:3,lit:'gold',litA:.8})});
  return blocks(B,{grid:.26,after(g,P,w){if(lights)halo(g,P([0,top+2,0]),w*18,'gold',.5)}})};
const fire=n=>{const B=centred(11,7),F=new Blocks(1,[-5.5,0,-3.5]);
  box(B,1,0,1,9,1,1,'wood',{fill:1.8});box(B,1,0,5,9,1,1,'wood',{fill:1.8});box(B,2,1,1,1,1,5,'wood',{fill:1.8});box(B,8,1,1,1,1,5,'wood',{fill:1.8});
  const h=n?[[0,0,2,1,0],[2,4,6,3,1],[1,3,4,5,1]]:[[0,1,2,0,0],[1,3,5,4,2],[1,5,3,2,1]];
  h.forEach((row,z)=>row.forEach((t,x)=>{for(let y=0;y<t;y++){const k=y/t;B.put(3+x,1+y,2+z,k>.72?'fire':k>.35?'amber':'gold',{fill:3,lit:k>.72?'fire':k>.35?'amber':'gold',litA:.82})}}));
  return blocks(B,{grid:.35,after(g,P,w){halo(g,P([0,2,1]),w*20,'gold',.35)},over:{turn:.5}})};
const lantern=()=>{const B=centred(5,5);box(B,1,0,1,3,1,3,'violet',{fill:1.6});box(B,2,1,2,1,5,1,'violet',{fill:1.8});box(B,1,6,1,3,3,3,'amber',{lit:'gold',litA:.85});box(B,0,9,0,5,1,5,'warm',{fill:2.4});box(B,1,10,1,3,1,3,'warm',{fill:2.4});return blocks(B,{after(g,P,w){halo(g,P([0,7.5,1.5]),w*11,'gold',.5)}})};
const gate=()=>{const B=centred(21,3);for(const x of[0,17]){box(B,x,0,0,4,1,3,'ice',{fill:1.6});box(B,x+(x?1:0),1,0,3,11,3,'ice',{fill:1.5})}
  box(B,0,12,0,21,2,3,'ice',{fill:1.5});box(B,2,14,0,17,1,3,'ice',{fill:1.5});box(B,5,15,0,11,1,3,'warm',{fill:2.6});for(const x of[0,1,2,3,4,16,17,18,19,20])for(let z=0;z<3;z++)B.put(x,x<2||x>18?14:15,z,'warm',{fill:2.6});
  // The board hangs under the beam; the app writes the name on it
  const S=new Blocks(1,[-10.5,0,-1.5]);box(S,4,7,1,13,4,1,'coral',{fill:1.3});
  const p=pts(B,S);return{turn:.2,pts:p,draw(g,P,w){paint(g,P,[S],{w,grid:0,base:[10,12,34]});paint(g,P,[B],{w,grid:.26});for(const x of[-5,5])neon(g,[P([x,11,0]),P([x,12,0])],'warm',w)}}};
const bellFrame=()=>{const B=centred(13,5);for(const x of[1,10]){box(B,x,0,1,2,12,2,'wood',{fill:1.5});box(B,x-1,0,0,4,1,4,'snow',{fill:2})}box(B,0,12,0,13,1,5,'wood',{fill:1.5});box(B,1,13,0,11,1,5,'warm',{fill:2.4});box(B,3,14,0,7,1,5,'warm',{fill:2.4});box(B,5,15,1,3,1,3,'warm',{fill:2.4});return blocks(B,{over:{turn:.34}})};
const bell=()=>{const B=centred(7,7);box(B,3,7,3,1,2,1,'gold',{fill:2.6});box(B,2,6,2,3,1,3,'gold',{fill:2.4});box(B,1,2,1,5,4,5,'gold',{fill:2.4});box(B,0,1,0,7,1,7,'gold',{fill:2.4});box(B,3,0,3,1,1,1,'amber',{lit:'amber'});return blocks(B,{grid:.22,over:{turn:.34}})};
const bandstand=()=>{const W=15,B=centred(W,W);const oct=(x,z,n)=>{const e=Math.min(x,W-1-x)-n,f=Math.min(z,W-1-z)-n;return e>=0&&f>=0&&e+f>=3};
  for(let x=0;x<W;x++)for(let z=0;z<W;z++){if(oct(x,z,0))B.put(x,0,z,'violet',{fill:1.6});if(oct(x,z,1))B.put(x,1,z,'violet',{fill:1.7})}
  const ps=[[4,1],[10,1],[4,13],[10,13],[1,4],[1,10],[13,4],[13,10]];for(const[x,z]of ps)box(B,x,2,z,1,7,1,'amber',{fill:1.8});
  for(let i=0;i<5;i++)for(let x=0;x<W;x++)for(let z=0;z<W;z++)if(i<4?oct(x,z,i):Math.max(Math.abs(x-7),Math.abs(z-7))<=2)B.put(x,9+i,z,i%2?'cyan':'violet',{fill:1.7});
  B.put(7,14,7,'gold',{lit:'gold'}).put(7,15,7,'gold',{lit:'gold'});
  for(const x of[7])box(B,x-1,0,14,3,1,1,'violet',{fill:1.8});
  return blocks(B,{grid:.24,after(g,P,w){halo(g,P([0,2,2]),w*22,'amber',.35)},over:{turn:.3}})};

// ---- What the group raises
const snowWalrus=()=>{const W=17,D=13,B=centred(W,D),row=(y,x,z,w,d,c,o)=>box(B,x,y,z,w,1,d,c,o);
  for(let y=0;y<3;y++)row(y,y===2?0:1,y===2?0:1,y===2?17:15,y===2?13:11,'violet',{fill:1.7});
  const steps=[[2,1,13,10],[2,1,13,10],[3,2,11,9],[3,2,11,9],[4,2,9,8],[4,2,9,8],[4,2,9,8],[4,3,9,7],[5,3,7,6],[6,4,5,4]];
  steps.forEach(([x,z,w,d],i)=>row(3+i,x,z,w,d,'ice',{fill:1.7}));
  for(const x of[1,14])box(B,x,3,9,2,1,3,'ice',{fill:1.7});              // flippers
  box(B,5,6,10,7,2,2,'ice',{lit:'#e4f4ff',litA:.82});box(B,6,8,10,5,1,2,'ice',{lit:'#e4f4ff',litA:.82}); // muzzle
  box(B,7,8,11,3,1,1,'violet',{lit:'#8f74e6',litA:1});
  for(const x of[6,10])box(B,x,3,11,1,3,1,'amber',{lit:'amber',litA:.8});      // tusks
  return blocks(B,{grid:.24,after(g,P,w){for(const x of[-3,2])poly(g,quad(P,x,10,3.52,1,1.6),'warm')},over:{turn:.3}})};
const wish=()=>{const W=17,B=centred(W,W);const oct=(x,z,n)=>{const e=Math.min(x,W-1-x)-n,f=Math.min(z,W-1-z)-n;return e>=0&&f>=0&&e+f>=4};
  for(let x=0;x<W;x++)for(let z=0;z<W;z++){if(!oct(x,z,0))continue;if(oct(x,z,2)){B.put(x,0,z,'blue',{lit:(x+z)%5?'#1b3f9e':'#2f6fd0',litA:.85})}else{B.put(x,0,z,'ice',{fill:1.7});if(oct(x,z,1)||(x+z)%2)B.put(x,1,z,(x*3+z)%7<2?'violet':'ice',{fill:1.8})}}
  // The shell somebody wished with, over it
  const S=new Blocks(.8,[-7.2,8.4,0]);['..111..','.11111.','1111111','1111111','.11111.','..111..','..111..'].reverse().forEach((r,y)=>[...r].forEach((c,x)=>{if(c==='1')S.put(x,y,0,'gold',{fill:3,lit:(x%2)?'gold':'amber',litA:.8})}));
  const R=new Blocks(.8,[0,0,0]);for(const[x,y]of[[0,3],[-1,5.5],[-2,8]])R.put(x,y,0,'cyan',{fill:3,lit:'cyan',litA:.55});
  return{turn:.3,up:24,pts:pts(B,S,R),draw(g,P,w){paint(g,P,[B],{w,grid:.24});paint(g,P,[R],{w,grid:0});paint(g,P,[S],{w,grid:.3});halo(g,P([-4.4,11,0]),w*14,'gold',.3)}}};
const lighthouse=()=>{const W=17,D=11,B=centred(W,D);
  const rock=(y,x,z,w,d)=>{for(let i=0;i<w;i++)for(let k=0;k<d;k++){if(Math.min(i,w-1-i)+Math.min(k,d-1-k)<2)continue;B.put(x+i,y,z+k,'violet',{fill:1.5})}};
  rock(0,0,0,17,11);rock(1,1,0,14,10);rock(2,3,1,11,9);
  const oct=(y,r,c,o={})=>{for(let x=-r;x<=r;x++)for(let z=-r;z<=r;z++)if(Math.abs(x)+Math.abs(z)<=2*r-1)B.put(8+x,y,5+z,c,{fill:1.7,...o})};
  for(let y=3;y<16;y++)oct(y,y<9?3:2,y<4?'ice':(Math.floor((y-3)/3)%2?'cyan':'ice'),{fill:Math.floor((y-3)/3)%2?2.6:1.7});
  oct(16,3,'ice');oct(17,2,'gold',{lit:'gold',litA:.85});oct(18,2,'gold',{lit:'gold',litA:.85});oct(19,2,'gold',{lit:'gold',litA:.85});oct(20,3,'violet',{fill:2.2});oct(21,2,'violet',{fill:2.2});oct(22,1,'violet',{fill:2.2});B.put(8,23,5,'gold',{lit:'gold'});
  for(const y of[3,4,5])for(const x of[8])Object.assign(B.get(x,y,8)??{},{lit:'amber',litA:.9});
  for(const y of[7])Object.assign(B.get(8,y,8)??{},{lit:'gold'});for(const y of[13])Object.assign(B.get(8,y,7)??{},{lit:'gold'});
  return blocks(B,{grid:.22,after(g,P,w){halo(g,P([0,18.5,2]),w*18,'gold',.45)},over:{turn:.3}})};
const harbour=()=>{const Q=new Blocks(1,[-15,0,-3]);
  for(const x of[1,6,11])for(const z of[0,5])box(Q,x,0,z,1,3,1,'violet',{fill:1.8});
  box(Q,0,3,0,13,1,6,'wood',{fill:1.7});box(Q,2,4,1,1,6,1,'violet',{fill:1.8});box(Q,1,10,0,3,2,3,'amber',{lit:'gold',litA:.85});box(Q,1,12,0,3,1,3,'warm',{fill:2.4});box(Q,10,4,3,1,1,1,'violet',{fill:1.8});
  const B=new Blocks(1,[-1,0,-2]);
  box(B,2,0,0,11,1,5,'cyan',{fill:2});box(B,1,1,0,13,1,5,'cyan',{fill:2});box(B,0,2,0,15,1,5,'cyan',{fill:2});box(B,0,3,0,15,1,5,'snow',{fill:2});
  box(B,7,4,2,1,14,1,'wood',{fill:1.9});
  for(let y=0;y<10;y++){const r=Math.ceil((10-y)*.6);for(let i=0;i<r;i++)B.put(8+i,6+y,2,'snow',{fill:1.9});const l=Math.ceil((8-y)*.55);for(let i=0;i<l;i++)B.put(6-i,6+y,2,'amber',{fill:2.4,lit:'amber',litA:.35})}
  box(B,8,16,2,3,1,1,'mint',{lit:'mint',litA:.6});B.put(8,17,2,'mint',{lit:'mint',litA:.6});
  return{turn:.2,up:16,pts:pts(Q,B),draw(g,P,w){paint(g,P,[Q],{w,grid:.24});halo(g,P([-12.5,11,0]),w*12,'gold',.4);paint(g,P,[B],{w,grid:.24})}}};
const longTable=()=>{const W=23,B=centred(W,9);
  for(const z of[0,7]){for(const x of[2,19])box(B,x,0,z+(z?0:0),2,2,1,'wood',{fill:1.5});box(B,1,2,z,21,1,2,'wood',{fill:1.8})}
  for(const x of[3,18])box(B,x,0,3,2,4,2,'wood',{fill:1.5});box(B,0,4,2,23,1,5,'wood',{fill:1.8});
  for(let x=0;x<W;x++)Object.assign(B.get(x,4,4),{c:'cyan',lit:'cyan',litA:.35});
  for(const x of[4,11,18]){box(B,x,5,4,1,2,1,'amber',{lit:'gold',litA:.9});B.put(x,7,4,'violet',{fill:2.6})}
  [[2,'cyan'],[8,'mint'],[14,'violet'],[21,'pink']].forEach(([x,c])=>B.put(x,5,5,c,{fill:2,lit:c,litA:.45}));
  return blocks(B,{grid:.24,after(g,P,w){for(const x of[-7,0,7])halo(g,P([x,6,0]),w*8,'gold',.35)},over:{turn:.2}})};
/** The village's one lantern, which hangs from an arm: its foot is its ring. */
const hanging=()=>{const B=centred(5,5);box(B,0,0,0,5,1,5,'wood',{fill:1.9});box(B,1,1,1,3,4,3,'amber',{lit:'gold',litA:.9});for(const x of[0,4])for(const z of[0,4])box(B,x,1,z,1,4,1,'wood',{fill:1.9});box(B,0,5,0,5,1,5,'wood',{fill:1.9});box(B,1,6,1,3,1,3,'warm',{fill:2.4});B.put(2,7,2,'wood',{fill:1.9});return blocks(B,{grid:.2,after(g,P,w){halo(g,P([0,3,1.5]),w*11,'gold',.5)}})};

const flag=c=>{const B=centred(3,3);box(B,0,0,0,3,1,3,'snow',{fill:2});box(B,1,1,1,1,12,1,'wood',{fill:1.9});B.put(1,13,1,'gold',{lit:'gold'});
  [[8,3],[9,5],[10,6],[11,5],[12,3]].forEach(([y,n])=>{for(let i=0;i<n;i++)B.put(2+i,y,1,c,{fill:2.6,lit:c,litA:.45})});return blocks(B,{grid:.24,over:{turn:.3}})};

const bear={bear:true,c:'ice'};
// name: [thing, its width on screen at 1920 x 1080, picture pixels for each of those]
const THINGS={'igloo-awake':[stacked(bear),290,2],'igloo-asleep':[stacked({...bear,asleep:true}),290,2]};
for(const c in GLOWS){THINGS[`little-${c}`]=[stacked({c}),175,2.4];THINGS[`little-${c}-away`]=[stacked({c,lit:false}),175,2.4]}
Object.assign(THINGS,{'campfire-a':[fire(0),105,3],'campfire-b':[fire(1),105,3],spruce:[spruce(),105,3],'great-spruce':[spruce(true),200,2.2],lantern:[lantern(),50,4],gate:[gate(),245,2],'bell-frame':[bellFrame(),130,3],bell:[bell(),50,4,true],bandstand:[bandstand(),175,2.5],
  'snow-walrus':[snowWalrus(),110,3.5],'wishing-hole':[wish(),135,3],lighthouse:[lighthouse(),180,2.4],harbour:[harbour(),240,2],'long-table':[longTable(),175,2.6],'square-lantern':[hanging(),36,6,true]});
for(const c in GLOWS)THINGS['flag-'+c]=[flag(c),52,4.5];
// On the Minecraft page's island, seen as its blocks are: straight on to a corner, from far away.
// The last number is how many of a block go in one of the island's.
const isle=(t,n)=>[{...t,turn:Math.PI/4,up:Math.asin(24/47)*180/Math.PI},0,2.5,false,n];
Object.assign(THINGS,{'isle-igloo-awake':isle(stacked(bear),13/3),'isle-igloo-asleep':isle(stacked({...bear,asleep:true}),13/3),'isle-spruce':isle(spruce(),9),'isle-great-spruce':isle(spruce(true),13),'isle-flag':isle(flag('mint'),8),'isle-fire':isle(fire(1),12)});
/** One thing on a see-through canvas, cut to its own size, with where its foot is (or, for what hangs, its top). */
function picture([t,show,x,hangs,isle]){const line=1.7*x,pad=line*2.2,at=cam(t.turn,t.up??20,isle?9000:70),p=t.pts.map(at(1000,0,0)),lo=k=>Math.min(...p.map(q=>q[k])),hi=k=>Math.max(...p.map(q=>q[k]));
  // Half an island block across is 47 of the island's own points.
  const one=at(1000,0,0),k=isle?47*x/isle/(one([1,0,0])[0]-one([0,0,0])[0]):(Math.round(show*x)-2*pad)/(hi(0)-lo(0)),W=Math.round((hi(0)-lo(0))*k+2*pad),H=Math.ceil((hi(1)-lo(1))*k+pad+line*.8),c=document.createElement('canvas');c.width=W;c.height=H;const P=at(1000*k,pad-lo(0)*k,pad-lo(1)*k);t.draw(c.getContext('2d'),P,line);
  const f=P([0,0,0]);return{canvas:c,unit:isle?x:0,size:[W,H],foot:[f[0],hangs?pad:f[1]]}}
