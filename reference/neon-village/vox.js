// Neon blocks in true perspective, painted back to front.
const HEX={cyan:'#7ff0ff',coral:'#ff8a7a',mint:'#5ef2c2',amber:'#ffb36b',violet:'#b49cff',pink:'#ff6fb5',blue:'#6fb1ff',warm:'#fff3e0',line:'#5d6792',deep:'#3a4a86'};
const rgb=h=>[1,3,5].map(i=>parseInt(h.slice(i,i+2),16)),BG=[7,11,31];
const mix=(a,b,t)=>a.map((v,i)=>v+(b[i]-v)*t),css=(c,a=1)=>`rgba(${c.map(Math.round).join()},${a})`;
function camera(o){ // eye, look, f (pixels), cx, cy
  const s=(a,b)=>a.map((v,i)=>v-b[i]),d=(a,b)=>a[0]*b[0]+a[1]*b[1]+a[2]*b[2],n=a=>{const l=Math.hypot(...a);return a.map(v=>v/l)},x=(a,b)=>[a[1]*b[2]-a[2]*b[1],a[2]*b[0]-a[0]*b[2],a[0]*b[1]-a[1]*b[0]];
  const f=n(s(o.look,o.eye)),r=n(x(f,[0,1,0])),u=x(r,f);
  const P=p=>{const q=s(p,o.eye),z=d(q,f);return[o.cx+d(q,r)*o.f/z,o.cy-d(q,u)*o.f/z,z]};P.eye=o.eye;return P}
const N=[[1,0,0],[-1,0,0],[0,1,0],[0,-1,0],[0,0,1],[0,0,-1]];
// one set of same-size blocks. map key "x,y,z" -> {c, dim, fill, off}
class Blocks{
  constructor(size=1,at=[0,0,0]){this.s=size;this.at=at;this.m=new Map()}
  put(x,y,z,c,o={}){this.m.set(x+','+y+','+z,{x,y,z,c,...o});return this}
  get(x,y,z){return this.m.get(x+','+y+','+z)}
  faces(P,out,back=false){const s=this.s,[ax,ay,az]=this.at;
    for(const b of this.m.values()){const base=[ax+b.x*s,ay+b.y*s,az+b.z*s];
      for(const n of N){const nb=this.get(b.x+n[0],b.y+n[1],b.z+n[2]);if(nb)continue;
        const i=n.findIndex(v=>v),c=base.map((v,k)=>v+s/2+(k===i?n[i]*s/2:0));
        if(((P.eye[0]-c[0])*n[0]+(P.eye[1]-c[1])*n[1]+(P.eye[2]-c[2])*n[2]<=0)!==back)continue;
        const j=(i+1)%3,k=(i+2)%3,q=(a,e)=>{const p=[...c];p[j]+=a*s/2;p[k]+=e*s/2;return P(p)};
        const pts=[q(-1,-1),q(1,-1),q(1,1),q(-1,1)];if(pts.some(p=>p[2]<.3))continue;
        const step=(a,e)=>{const d=[0,0,0];d[j]=a;d[k]=e;return d};
        const edges=[step(0,-1),step(1,0),step(0,1),step(-1,0)].map((d,w)=>{const o=this.get(b.x+d[0],b.y+d[1],b.z+d[2]),up=this.get(b.x+d[0]+n[0],b.y+d[1]+n[1],b.z+d[2]+n[2]);return{a:pts[w],b:pts[(w+1)%4],soft:!!o&&!up&&o.c===b.c&&!o.off===!b.off,inner:!!up}});
        out.push({pts,edges,n,b,d:Math.hypot(...c.map((v,t)=>v-P.eye[t])),px:s*0+Math.hypot(pts[0][0]-pts[2][0],pts[0][1]-pts[2][1])});
      }}}
}
/** o.fog(d) 0..1 toward o.air; o.w line width; o.grid strength of the lines inside a surface; o.glow */
function paint(g,P,sets,o={}){const F=o.faces??[];if(!o.faces){for(const s of sets)s.faces(P,F);F.sort((a,b)=>b.d-a.d)}
  const air=o.air??BG,w=o.w??2;
  for(const f of F){const t=o.fog?o.fog(f.d):0,col=mix(rgb(HEX[f.b.c]??f.b.c),air,t),off=f.b.off,lum=f.b.lum??1;
    const side=f.n[1]>0?.2:f.n[2]?.12:.07;let fill=mix(o.base??BG,col,(f.b.fill??1)*side*(off?.35:1));
    g.beginPath();f.pts.forEach((p,i)=>g[i?'lineTo':'moveTo'](p[0],p[1]));g.closePath();g.fillStyle=css(fill,o.a??1);g.fill();if(!o.a){g.strokeStyle=css(fill);g.lineWidth=.8;g.stroke()}
    if(f.b.lit){g.fillStyle=css(rgb(HEX[f.b.lit]??f.b.lit),f.b.litA??.9);g.fill()}
    g.lineCap='butt';
    for(const e of f.edges){const L=(wd,a)=>{g.beginPath();g.moveTo(e.a[0],e.a[1]);g.lineTo(e.b[0],e.b[1]);g.lineWidth=wd;g.strokeStyle=css(col,a);g.stroke()};
      if(e.soft){const a=(o.grid??.2)*(1-t)*(off?.5:1)*Math.min(1,f.px/14);if(a>.02)L(w*.55,a)}
      else{const a=(off?.3:1)*lum*(1-t*.55);if((o.glow??1)&&!off&&!e.inner){L(w*5,.07*a*(o.glow??1));L(w*2.6,.13*a*(o.glow??1))}g.lineCap='round';L(w*(1-t*.5),a);g.lineCap='butt'}}
  }
  return F}
function rng(s){return()=>{s|=0;s=s+0x6D2B79F5|0;let t=Math.imul(s^s>>>15,1|s);t=t+Math.imul(t^t>>>7,61|t)^t;return((t^t>>>14)>>>0)/4294967296}}
