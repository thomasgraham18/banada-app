// The neon cube icons: one block per app, in its own colour, with something standing on it.
// icon(app, px, small) -> SVG text. app: 'banada' | 'admin' | 'panel' | 'mc' (Banada MC, the Minecraft pack).
// The drawing gets simpler below 64 px and again below 32 px. `small` draws that
// smaller size's version at px, e.g. icon('banada', 256, 32) for the taskbar.
// render.js beside this makes the files.
const H={cyan:'#7ff0ff',mint:'#5ef2c2',amber:'#ffb36b',violet:'#b49cff',coral:'#ff8a7a',warm:'#fff3e0',gold:'#ffc46b',navy:'#070b1f'};
const COL={banada:'#62dcff',admin:'#a988ff',panel:'#ffa64d',mc:'#4fe08f'};
const K=Math.cos(Math.PI/6),hx=h=>[1,3,5].map(i=>parseInt(h.slice(i,i+2),16));
const mix=(a,b,t)=>'#'+hx(a).map((v,i)=>Math.round(v+(hx(b)[i]-v)*t).toString(16).padStart(2,'0')).join('');
function icon(app,px,small=0){
  const tier=px>=64&&!small?2:px>=32?1:0,col=COL[app];
  const out=px;if(small)px=small;
  const w=tier==2?5.5:tier==1?256/px*1.45:256/px*1.1;
  const F=tier==2?[.3,.19,.11]:tier==1?[.55,.36,.2]:[.68,.44,.25];
  const pad=tier==2?15:w/2+256/px*.35;
  let s=100,ox=0,oy=0,box4=[1e9,1e9,-1e9,-1e9],seg,hot,under;
  const P=(x,y,z)=>{const p=[ox+(x-z)*K*s,oy+((x+z)/2-y)*s];box4=[Math.min(box4[0],p[0]),Math.min(box4[1],p[1]),Math.max(box4[2],p[0]),Math.max(box4[3],p[1])];return p};
  const pt=a=>a.map(p=>P(...p).map(v=>v.toFixed(2)).join()).join(' ');
  const add=x=>seg.push(x);
  const poly=(a,f,o=1)=>`<polygon points="${pt(a)}" fill="${f}"${o<1?` fill-opacity="${o}"`:''}/>`;
  const line=(a,c,k=1,o=1,close=0)=>`<poly${close?'gon':'line'} points="${pt(a)}" fill="none" stroke="${c}" stroke-width="${(w*k).toFixed(2)}"${o<1?` stroke-opacity="${o}"`:''} stroke-linejoin="round" stroke-linecap="round"/>`;
  const face=(f,c)=>mix(H.navy,c,F[f]);
  const quad=f=>[f(0,0),f(1,0),f(1,1),f(0,1)];
  const grid=(f,n,m,c)=>{if(tier<2)return;for(let i=1;i<n;i++)add(line([f(i/n,0),f(i/n,1)],c,.36,.28));for(let j=1;j<m;j++)add(line([f(0,j/m),f(1,j/m)],c,.36,.28));};
  // the block: its three seen sides, h high
  const L=h=>(u,v)=>[u,h*(1-v),1],R=h=>(u,v)=>[1,h*(1-v),1-u],T=h=>(u,v)=>[u,h,v];
  const back=(x0,x1,y0,y1,z0,z1)=>{under+=`<polygon points="${pt([[x0,y1,z1],[x0,y1,z0],[x1,y1,z0],[x1,y0,z0],[x1,y0,z1],[x0,y0,z1]])}" fill="${H.navy}" stroke="${H.navy}" stroke-width="${tier==2?w+15:w+256/px*1.1}" stroke-linejoin="round"/>`};
  const fills=(h,c)=>{back(0,1,0,h,0,1);add(poly(quad(T(h)),face(0,c)));add(poly(quad(L(h)),face(1,c)));add(poly(quad(R(h)),face(2,c)));};
  const rim=(h,c)=>{add(line([L(h)(1,0),L(h)(1,1)],c));add(line([[0,h,1],[0,0,1],[1,0,1],[1,0,0],[1,h,0]],c));add(line(quad(T(h)),c,1,1,1));};
  function box(x0,x1,y0,y1,z0,z1,c,o={}){back(x0,x1,y0,y1,z0,z1);
    const t=[[x0,y1,z1],[x0,y1,z0],[x1,y1,z0],[x1,y1,z1]],l=[[x0,y1,z1],[x1,y1,z1],[x1,y0,z1],[x0,y0,z1]],r=[[x1,y1,z1],[x1,y1,z0],[x1,y0,z0],[x1,y0,z1]];
    [t,l,r].forEach((q,i)=>add(poly(q,o.lit?mix(H.navy,c,[.95,.85,.65][i]):face(i,c))));if(o.lit&&tier==2)hot+=poly(l,c);
    [t,l,r].forEach(q=>add(line(q,c,o.k||1,1,1)));}
  const glowing=(a,c,edge,k=.7)=>{add(poly(a,c));if(tier==2)hot+=poly(a,c);if(edge)add(line(a,edge,k,1,1));};
  const steps=(f,d,c,base)=>{const p=[f(0,0)],q=[];d.forEach((v,i)=>{for(const u of [i,i+1])q.push(f(u/d.length,v))});add(poly([...p,...q,f(1,0)],base));if(tier)add(line(q,c));};

  function top(){
    const h=tier==2?.5:tier==1?.46:.42,l=L(h),r=R(h),t=T(h);
    fills(h,col);
    if(tier==2){steps(l,[.3,.55,.3,.75,.5,.3],col,mix(H.navy,col,.34));steps(r,[.3,.55,.3,.7,.5,.3],col,mix(H.navy,col,.24));grid(l,6,3,col);grid(r,6,3,col);grid(t,6,6,col);}
    rim(h,col);
    if(app=='banada'){const c=H.warm;
      if(tier==2){box(.17,.83,h,h+.32,.17,.83,c);box(.27,.73,h+.32,h+.54,.27,.73,c);box(.38,.62,h+.54,h+.66,.38,.62,c);glowing([[.36,h,.83],[.36,h+.23,.83],[.62,h+.23,.83],[.62,h,.83]],'#ffc65c','#fff0c4');}
      else if(tier==1){box(.14,.86,h,h+.36,.14,.86,c,{k:.8});box(.3,.7,h+.36,h+.6,.3,.7,c,{k:.8});glowing([[.33,h,.86],[.33,h+.27,.86],[.67,h+.27,.86],[.67,h,.86]],'#ffb545');}
      else{box(.12,.88,h,h+.5,.12,.88,c,{k:.8});glowing([[.3,h,.88],[.3,h+.34,.88],[.7,h+.34,.88],[.7,h,.88]],'#ffa733');}}
    if(app=='admin'){const c=H.warm,a=tier==2?.35:.3,b=1-a;box(a,b,h,h+.62,a,b,c,{k:tier==2?1:.8});if(tier==2)for(const y of [.2,.41])add(line([[a,h+y,b],[b,h+y,b],[b,h+y,a]],c,.45,.5));
      const e=tier==2?.06:.08;box(a-e,b+e,h+.62,h+(tier==2?.92:.98),a-e,b+e,'#ffc65c',{lit:1,k:.8});}
    if(app=='panel'){const c=H.warm,n=tier?3:2,g=tier?.2:.31,a=.13,b=.87;
      for(let i=0;i<n;i++){const y=h+i*(g+(tier==2?.03:0));box(a,b,y,y+g,a,b,c,{k:tier==2?.9:.7});const m=tier==2?.055:.05;glowing([[a+.08,y+m,b],[a+.08,y+g-m,b],[a+(tier?.26:.36),y+g-m,b],[a+(tier?.26:.36),y+m,b]],H.mint);if(tier==2)add(line([[.5,y+g/2,b],[.76,y+g/2,b]],c,.6,.7));}}
    if(app=='mc'){const q=tier==2?.4:.36;box(q,1-q,h,h+.5,q,1-q,H.amber,{k:tier==2?1:.8});const e=tier==2?.17:.13;box(e,1-e,h+.44,h+.9,e,1-e,H.mint);if(tier==2)box(.36,.64,h+.9,h+1.08,.36,.64,H.mint);}
  }
  const draw=()=>{seg=[];hot='';under='';top();};
  draw();const [a,b,c,d]=box4,sc=Math.min((256-2*pad)/(c-a),(256-2*pad)/(d-b));s=100*sc;ox=128-(a+c)/2*sc;oy=128-(b+d)/2*sc;draw();
  const lit=seg.filter(x=>x.includes('fill="none"')&&!x.includes('stroke-opacity')).join('');
  // the lines' glow lies behind the blocks, the lamps' in front
  const lines=tier==2?`<g filter="url(#g)" opacity=".5">${lit}</g>`:'',lamps=tier==2?`<g filter="url(#h)" opacity=".7">${hot}</g>`:'';
  return `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 256 256" width="${out}" height="${out}"><defs><filter id="g" x="-20%" y="-20%" width="140%" height="140%"><feGaussianBlur stdDeviation="5"/></filter><filter id="h" x="-50%" y="-50%" width="200%" height="200%"><feGaussianBlur stdDeviation="8"/></filter></defs>${under}${lines}${seg.join('')}${lamps}</svg>`;
}
if(typeof module!='undefined')module.exports={icon,COL};
